//! Normal placement, restart and duplicate imports share one commit boundary.
//! No external work runs with a SQLite write transaction open.
use std::path::{Path, PathBuf};

use bokhylle_acquisition::state::AcquisitionStatus;
use bokhylle_core::BookFormat;
use bokhylle_importer::Limits;
use serde_json::json;
use sqlx::FromRow;

use crate::{
    AppState,
    acquisition::{self, Acquisition},
    error::AppError,
    library, paths,
};

#[derive(FromRow, Clone, Debug, PartialEq)]
struct Placement {
    book_id: i64,
    target_path: String,
    sha256: String,
    size: i64,
    format: String,
    source_path: Option<String>,
}

const PENDING: &str = "SELECT book_id, target_path, sha256, size, format, source_path
    FROM pending_imports WHERE acquisition_id = ?";

fn changed() -> AppError {
    AppError::Conflict("The placed file no longer matches this import.".into())
}

struct Verified {
    path: PathBuf,
    format: BookFormat,
    mtime: Option<i64>,
}

impl Placement {
    async fn verify(&self, state: &AppState, book_id: i64) -> Result<Option<Verified>, AppError> {
        if self.book_id != book_id
            || self.size <= 0
            || self.size as u64 > Limits::default().max_file_bytes
        {
            return Err(changed());
        }
        let format = BookFormat::from_db(&self.format).ok_or_else(changed)?;
        let target = PathBuf::from(&self.target_path);
        if target
            .extension()
            .and_then(|p| p.to_str())
            .and_then(BookFormat::from_extension)
            != Some(format)
        {
            return Err(changed());
        }
        let root = state.paths.library_root.clone();
        let expected = self.sha256.clone();
        let size = self.size;
        tokio::task::spawn_blocking(move || {
            let Some(path) = paths::existing_library_file(&root, &target)? else {
                return Ok(None);
            };
            let metadata = std::fs::metadata(&path)?;
            if metadata.len() != size as u64 || library::hash_file(&path)? != expected {
                return Ok(None);
            }
            let mtime = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            Ok(Some(Verified {
                path,
                format,
                mtime,
            }))
        })
        .await
        .map_err(|e| AppError::Unavailable(e.to_string()))?
    }
}

pub(super) async fn resume(state: &AppState, job: &Acquisition) -> Result<bool, AppError> {
    let Some(pending) = sqlx::query_as::<_, Placement>(PENDING)
        .bind(&job.id)
        .fetch_optional(&state.db)
        .await?
    else {
        return Ok(false);
    };
    let Some(verified) = pending.verify(state, job.book_id).await? else {
        // Keep the evidence until a trusted source is selected to supersede it.
        tracing::warn!(acquisition_id = %job.id, "import.pending.stale");
        return Ok(false);
    };
    commit(state, &job.id, pending, verified, Origin::Resumed).await?;
    Ok(true)
}

pub(super) async fn placed(state: &AppState, id: &str, book_id: i64) -> Result<(), AppError> {
    let pending: Placement = sqlx::query_as(PENDING)
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    let verified = pending.verify(state, book_id).await?.ok_or_else(changed)?;
    commit(state, id, pending, verified, Origin::Placed).await
}

pub(super) async fn duplicate(
    state: &AppState,
    id: &str,
    book_id: i64,
    file_id: i64,
    digest: &str,
) -> Result<(), AppError> {
    let file: Placement = sqlx::query_as(
        "SELECT e.book_id, f.path AS target_path, f.sha256, f.size,
        f.format, f.source_path FROM available_book_files f JOIN editions e ON e.id = f.edition_id
        WHERE f.id = ? AND f.sha256 = ? AND e.book_id = ?",
    )
    .bind(file_id)
    .bind(digest)
    .bind(book_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(changed)?;
    let verified = file.verify(state, book_id).await?.ok_or_else(changed)?;
    commit(state, id, file, verified, Origin::Existing(file_id)).await
}

/// Earlier releases recorded the exact file and path in import.completed
/// just after clearing the journal. Never guess from a book's newest edition.
pub(super) async fn resume_legacy(state: &AppState, job: &Acquisition) -> Result<bool, AppError> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT DISTINCT f.id, f.sha256 FROM acquisition_events event
         JOIN available_book_files f ON f.id = json_extract(event.detail, '$.fileId')
           AND f.path = json_extract(event.detail, '$.path')
         JOIN editions e ON e.id = f.edition_id
         WHERE event.acquisition_id = ? AND e.book_id = ? AND event.event = 'import.completed'
           AND json_valid(event.detail) AND NOT EXISTS (SELECT 1 FROM pending_imports WHERE acquisition_id = ?)
           AND f.source_path = ? AND f.imported_at >= ? LIMIT 2",
    ).bind(&job.id).bind(job.book_id).bind(&job.id).bind(&job.content_path)
        .bind(job.created_at).fetch_all(&state.db).await?;
    let [(file_id, digest)] = rows.as_slice() else {
        return Ok(false);
    };
    duplicate(state, &job.id, job.book_id, *file_id, digest).await?;
    Ok(true)
}

enum Origin {
    Placed,
    Resumed,
    Existing(i64),
}

async fn commit(
    state: &AppState,
    id: &str,
    file: Placement,
    verified: Verified,
    origin: Origin,
) -> Result<(), AppError> {
    let mut tx = state
        .db
        .begin_with(sqlx::AssertSqlSafe("BEGIN IMMEDIATE".to_string()))
        .await?;
    if !matches!(origin, Origin::Existing(_)) {
        let journal: Option<Placement> = sqlx::query_as(PENDING)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        if journal.as_ref() != Some(&file) {
            return Err(changed());
        }
    }
    let existing: Option<i64> = sqlx::query_scalar(
        "SELECT f.id FROM available_book_files f JOIN editions e ON e.id = f.edition_id
         WHERE e.book_id = ? AND f.sha256 = ? AND f.path = ? AND f.format = ? AND f.size = ?",
    )
    .bind(file.book_id)
    .bind(&file.sha256)
    .bind(&file.target_path)
    .bind(&file.format)
    .bind(file.size)
    .fetch_optional(&mut *tx)
    .await?;
    let file_id = match (existing, &origin) {
        (Some(file_id), Origin::Existing(expected)) if file_id != *expected => {
            return Err(changed());
        }
        (Some(file_id), _) => file_id,
        (None, Origin::Existing(_)) => return Err(changed()),
        (None, _) => {
            // A digest belonging to another book or a different file at this
            // path must never satisfy this request.
            if sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM book_files
                WHERE path = ? OR sha256 = ?)",
            )
            .bind(&file.target_path)
            .bind(&file.sha256)
            .fetch_one(&mut *tx)
            .await?
            {
                return Err(changed());
            }
            library::add_file_tx(
                &mut tx,
                file.book_id,
                Path::new(&file.target_path),
                verified.format,
                file.size,
                &file.sha256,
                verified.mtime,
                file.source_path.as_deref(),
            )
            .await?
        }
    };
    let (event, detail) = match origin {
        Origin::Existing(_) => (
            "import.duplicate",
            json!({"reason":"same_file","fileId":file_id}),
        ),
        _ => (
            if matches!(origin, Origin::Placed) {
                "import.completed"
            } else {
                "import.resumed"
            },
            json!({"fileId":file_id,"path":verified.path,"format":file.format}),
        ),
    };
    acquisition::insert_event_tx(&mut tx, id, event, Some(detail)).await?;
    let result = sqlx::query(
        "UPDATE acquisitions SET ready_file_id = ?, ready_sha256 = ?,
        completion_pending = 1, error_code = NULL, error_message = NULL
        WHERE id = ? AND book_id = ? AND status = 'IMPORTING'",
    )
    .bind(file_id)
    .bind(&file.sha256)
    .bind(id)
    .bind(file.book_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() != 1 {
        return Err(changed());
    }
    acquisition::transition_tx(
        &mut tx,
        id,
        AcquisitionStatus::Importing,
        AcquisitionStatus::Ready,
        Some(json!({"fileId":file_id})),
    )
    .await?;
    sqlx::query("DELETE FROM pending_imports WHERE acquisition_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let notices: Vec<(i64, String)> = sqlx::query_as(
        "INSERT INTO notifications(user_id, kind, title, acquisition_id, book_id)
         SELECT r.user_id, 'ready', 'Added to your library: ' || b.title, r.acquisition_id, b.id
         FROM acquisition_requests r JOIN books b ON b.id = ?
         WHERE r.acquisition_id = ? AND NOT EXISTS (SELECT 1 FROM notifications n
           WHERE n.user_id = r.user_id AND n.kind = 'ready' AND n.acquisition_id = r.acquisition_id)
         RETURNING user_id, title",
    )
    .bind(file.book_id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    tracing::info!(acquisition_id = id, file_id, "import.ready");
    library::covers::imported(
        state,
        file.book_id,
        &verified.path,
        verified.format,
        &file.sha256,
    )
    .await;
    for (user_id, title) in notices {
        if let Err(error) =
            crate::notifications::send_email(&state.db, user_id, "ready", &title, None).await
        {
            tracing::warn!(user_id, %error, "notification.email.failed");
        }
    }
    finish(state, id, file.book_id, file_id).await
}

/// An administrator accepted a replacement or explicitly deleted this copy.
/// A late restart must not send a different revision, remove the download,
/// or leave an orphaned cleanup marker blocking the original book forever.
pub(crate) async fn retire_file(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    file_id: i64,
    reason: &str,
) -> Result<(), AppError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "UPDATE acquisitions SET completion_pending = 0
         WHERE ready_file_id = ? AND status = 'READY' AND completion_pending = 1 RETURNING id",
    )
    .bind(file_id)
    .fetch_all(&mut **tx)
    .await?;
    for id in ids {
        sqlx::query(
            "UPDATE acquisition_requests SET deliver_on_ready=0
                    WHERE acquisition_id=? AND deliver_on_ready=1",
        )
        .bind(&id)
        .execute(&mut **tx)
        .await?;
        acquisition::insert_event_tx(
            tx,
            &id,
            "import.follow_up.skipped",
            Some(json!({"fileId": file_id, "reason": reason})),
        )
        .await?;
    }
    Ok(())
}

// A restart can occur long after the successful transaction. Verify the
// actual copy before consuming any delivery intent or removing a download.
pub(super) async fn follow_up(state: &AppState, id: &str) -> Result<(), AppError> {
    let row: Option<(i64, i64)> = sqlx::query_as(
        "SELECT a.book_id, f.id FROM acquisitions a JOIN available_book_files f
           ON f.id = a.ready_file_id AND f.sha256 = a.ready_sha256
         JOIN editions e ON e.id = f.edition_id AND e.book_id = a.book_id
         WHERE a.id = ? AND a.status = 'READY' AND a.completion_pending = 1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let Some((book_id, file_id)) = row else {
        return Ok(());
    };
    verify_ready(state, id, book_id, file_id).await?;
    finish(state, id, book_id, file_id).await
}

async fn verify_ready(
    state: &AppState,
    id: &str,
    book_id: i64,
    file_id: i64,
) -> Result<(), AppError> {
    let file = sqlx::query_as::<_, Placement>(
        "SELECT a.book_id, f.path AS target_path, f.sha256, f.size, f.format, f.source_path
         FROM acquisitions a JOIN available_book_files f ON f.id = a.ready_file_id
         JOIN editions e ON e.id = f.edition_id AND e.book_id = a.book_id
         WHERE a.id = ? AND a.status = 'READY' AND a.completion_pending = 1
           AND f.id = ? AND f.sha256 = a.ready_sha256",
    )
    .bind(id)
    .bind(file_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(changed)?;
    file.verify(state, book_id).await?.ok_or_else(changed)?;
    Ok(())
}

async fn finish(state: &AppState, id: &str, book_id: i64, file_id: i64) -> Result<(), AppError> {
    super::deliver_if_requested(state, id, book_id, file_id).await?;
    if super::cleanup_requested(state, id).await? {
        // Sending can take minutes. Never delete a source on the strength
        // of the check that happened before sending.
        verify_ready(state, id, book_id, file_id).await?;
        super::cleanup_download(state, id).await?;
    }
    sqlx::query(
        "UPDATE acquisitions SET completion_pending = 0
        WHERE id = ? AND status = 'READY' AND ready_file_id = ?",
    )
    .bind(id)
    .bind(file_id)
    .execute(&state.db)
    .await?;
    Ok(())
}
