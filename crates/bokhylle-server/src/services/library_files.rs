//! A deletion request keeps its exact file rows until all expected files have
//! been removed. A failed unlink or interrupted request can be retried from
//! Library health without removing a new file that now occupies the path.
use std::path::{Path, PathBuf};

use sqlx::{FromRow, SqliteConnection};

use crate::{AppState, error::AppError, library, paths};

#[derive(Clone, PartialEq, FromRow)]
struct File {
    id: i64,
    path: String,
    sha256: String,
    delete_scope: Option<String>,
    replacement_sha256: Option<String>,
}

fn conflict() -> AppError {
    AppError::Conflict(
        "These files have changed. Check Library health before deleting anything.".into(),
    )
}

async fn files(
    conn: &mut SqliteConnection,
    book_id: i64,
    file_id: Option<i64>,
) -> Result<Vec<File>, AppError> {
    Ok(sqlx::query_as(
        "SELECT f.id, f.path, f.sha256, f.delete_scope, f.replacement_sha256
         FROM book_files f JOIN editions e ON e.id = f.edition_id
         WHERE e.book_id = ? AND (? IS NULL OR f.id = ?) ORDER BY f.id",
    )
    .bind(book_id)
    .bind(file_id)
    .bind(file_id)
    .fetch_all(conn)
    .await?)
}

async fn ensure_idle(conn: &mut SqliteConnection, book_id: i64) -> Result<(), AppError> {
    let active = bokhylle_acquisition::state::AcquisitionStatus::protected_states_sql();
    let sql = format!(
        "SELECT EXISTS(SELECT 1 FROM acquisitions a WHERE a.book_id = ?
            AND (a.status IN ({active}) OR (a.completion_pending = 1 AND EXISTS (
                SELECT 1 FROM acquisition_requests r WHERE r.acquisition_id = a.id AND r.deliver_on_ready = 1))))
        OR EXISTS(SELECT 1 FROM deliveries WHERE book_id = ? AND status = 'PENDING')
        OR EXISTS(SELECT 1 FROM pending_imports WHERE book_id = ?)
        OR EXISTS(SELECT 1 FROM watch_imports w JOIN book_files f ON f.sha256 = w.sha256
                  JOIN editions e ON e.id = f.edition_id WHERE e.book_id = ?
                  AND (w.status = 'placing' OR w.cleanup_pending = 1))"
    );
    if sqlx::query_scalar::<_, bool>(sqlx::AssertSqlSafe(sql))
        .bind(book_id)
        .bind(book_id)
        .bind(book_id)
        .bind(book_id)
        .fetch_one(conn)
        .await?
    {
        return Err(AppError::Conflict(
            "This book still has an import or delivery in progress.".into(),
        ));
    }
    Ok(())
}

async fn check_files(root: PathBuf, files: Vec<File>, remove: bool) -> Result<(), AppError> {
    tokio::task::spawn_blocking(move || {
        if !root.is_dir() {
            return Err(AppError::Unavailable("The library folder is unavailable. Check the mount and retry.".into()));
        }
        for file in files {
            let Some(path) = paths::existing_library_file(&root, Path::new(&file.path))? else {
                continue;
            };
            library::reconcile::verify(&root, &path, &file.sha256)?;
            if remove {
                std::fs::remove_file(&path)?;
                #[cfg(unix)]
                std::fs::File::open(path.parent().ok_or_else(conflict)?)?.sync_all()?;
            }
        }
        Ok::<_,AppError>(())
    }).await.map_err(|e| AppError::Unavailable(e.to_string()))?
    .map_err(|error| {
        tracing::warn!(%error, "library.delete.incomplete");
        match error {
            AppError::Library(_) => AppError::Unavailable(
                "Deletion is incomplete. Check the library folder and its permissions, then retry in Library health.".into()),
            other => other,
        }
    })
}

pub async fn delete(state: &AppState, book_id: i64, file_id: Option<i64>) -> Result<(), AppError> {
    let scope = if file_id.is_some() { "file" } else { "book" };
    let mut items = files(&mut *state.db.acquire().await?, book_id, file_id).await?;
    if file_id.is_some() && items.is_empty() {
        return Err(AppError::NotFound("File not found".into()));
    }
    let retry = items.iter().any(|f| f.delete_scope.is_some());
    if items.iter().any(|f| {
        f.replacement_sha256.is_some() || (retry && f.delete_scope.as_deref() != Some(scope))
    }) {
        return Err(conflict());
    }
    // Check every path before starting a multi-file operation. Keep hashing and
    // unlinking off the async executor and outside SQLite transactions.
    check_files(state.paths.library_root.clone(), items.clone(), false).await?;
    let mut tx = state
        .db
        .begin_with(sqlx::AssertSqlSafe("BEGIN IMMEDIATE".to_string()))
        .await?;
    ensure_idle(&mut tx, book_id).await?;
    if files(&mut tx, book_id, file_id).await? != items {
        return Err(conflict());
    }
    for item in &mut items {
        crate::import_pipeline::retire_file(&mut tx, item.id, "deletion").await?;
        sqlx::query("UPDATE book_files SET delete_scope = ? WHERE id = ?")
            .bind(scope)
            .bind(item.id)
            .execute(&mut *tx)
            .await?;
        item.delete_scope = Some(scope.into());
    }
    if !items.is_empty() {
        tx.commit().await?;
        check_files(state.paths.library_root.clone(), items.clone(), true).await?;
        tx = state
            .db
            .begin_with(sqlx::AssertSqlSafe("BEGIN IMMEDIATE".to_string()))
            .await?;
        ensure_idle(&mut tx, book_id).await?;
        if files(&mut tx, book_id, file_id).await? != items {
            return Err(conflict());
        }
    }
    if let Some(id) = file_id {
        sqlx::query("DELETE FROM book_files WHERE id = ? AND delete_scope = 'file'")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(());
    }
    let cover: Option<String> = sqlx::query_scalar("SELECT cover_path FROM books WHERE id = ?")
        .bind(book_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Book not found".into()))?;
    sqlx::query("DELETE FROM books_fts WHERE rowid = ?")
        .bind(book_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM books WHERE id = ?")
        .bind(book_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    // Cover files can be shared. Never unlink an arbitrary metadata path.
    if let Some(cover) = cover {
        let used = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM books WHERE cover_path = ?)",
        )
        .bind(&cover)
        .fetch_one(&state.db)
        .await?;
        if !used {
            let dir = state.paths.config_dir.join("artwork").join("covers");
            let _ = tokio::task::spawn_blocking(move || {
                if let Ok(Some(path)) = paths::existing_library_file(&dir, Path::new(&cover))
                    && let Err(error) = std::fs::remove_file(path)
                {
                    tracing::warn!(%error, "library.cover.cleanup_failed");
                }
            })
            .await;
        }
    }
    Ok(())
}
