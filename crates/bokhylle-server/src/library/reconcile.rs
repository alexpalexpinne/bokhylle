//! File identity is independent of both a pathname and the book's editable title.
//! A mismatched digest is quarantined before parsing the new file. All reader
//! queries use available_book_files, including OPDS, KOReader and delivery.
use std::path::{Path, PathBuf};

use bokhylle_core::BookFormat;
use bokhylle_library::ScannedFile;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

use super::{ExtractedOrigin, Outcome};
use crate::{
    AppState,
    error::AppError,
    paths::{self, blocking},
};

pub(super) enum Classification {
    Existing(Outcome),
    New {
        digest: String,
        stamp: Option<String>,
    },
}

#[derive(FromRow)]
struct FileRow {
    id: i64,
    path: String,
    format: String,
    sha256: String,
    scan_stamp: Option<String>,
    replacement_sha256: Option<String>,
    delete_scope: Option<String>,
}

pub(super) struct Move {
    pub id: i64,
    old: String,
    file: ScannedFile,
    digest: String,
}

fn changed() -> AppError {
    AppError::Conflict("The file changed during this operation. Scan the library again.".into())
}

// Seconds alone miss quick replacements of the same size. On filesystems
// without a precise change stamp, read the digest instead of guessing.
fn stamp(meta: &std::fs::Metadata) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.ctime_nsec() != 0 || meta.mtime_nsec() != 0 {
            return Some(format!(
                "{}:{}:{}:{}:{}:{}:{}",
                meta.dev(),
                meta.ino(),
                meta.len(),
                meta.mtime(),
                meta.mtime_nsec(),
                meta.ctime(),
                meta.ctime_nsec()
            ));
        }
    }
    let _ = meta;
    None
}

/// Hold the original set of file rows stable between marking a whole book
/// for deletion and retrying it. A new edition must never join that set.
pub(crate) async fn ensure_not_deleting(
    tx: &mut Transaction<'_, Sqlite>,
    book_id: i64,
) -> Result<(), AppError> {
    if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM book_files f JOIN editions e ON e.id = f.edition_id
                       WHERE e.book_id = ? AND f.delete_scope = 'book')",
    )
    .bind(book_id)
    .fetch_one(&mut **tx)
    .await?
    {
        return Err(AppError::Conflict(
            "This book is being deleted. Try again after deletion finishes.".into(),
        ));
    }
    Ok(())
}

pub(super) async fn reserved(
    tx: &mut Transaction<'_, Sqlite>,
    path: &str,
) -> Result<bool, AppError> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_imports WHERE target_path = ?)")
            .bind(path)
            .fetch_one(&mut **tx)
            .await?,
    )
}

pub(crate) fn verify(
    root: &Path,
    path: &Path,
    digest: &str,
) -> Result<std::fs::Metadata, AppError> {
    let path = paths::library_target(root, path, false)?;
    let metadata = std::fs::metadata(&path)?;
    if super::hash_file(&path)? != digest || stamp(&metadata) != stamp(&std::fs::metadata(&path)?) {
        return Err(changed());
    }
    Ok(metadata)
}

/// Open the exact bytes belonging to the requested library entry. Reuse the
/// scanner's change stamp for PDF ranges, page turns and position updates. An
/// import or upgrade may not have a stamp until the first verified read.
#[derive(FromRow)]
pub(crate) struct ReaderEntry {
    path: String,
    pub size: i64,
    scan_stamp: Option<String>,
    pub sha256: String,
    pub format: String,
}

impl ReaderEntry {
    pub async fn open(
        &self,
        state: &AppState,
        id: i64,
    ) -> Result<(PathBuf, std::fs::File), AppError> {
        let root = state.paths.library_root.clone();
        let target = PathBuf::from(&self.path);
        let expected = self.sha256.clone();
        let size = self.size;
        let previous = self.scan_stamp.clone();
        let (path, file, updated) = blocking(move || {
            use std::io::{Read, Seek};
            let missing = || AppError::NotFound("readable file is missing on disk".into());
            let path = paths::existing_library_file(&root, &target)
                .map_err(|_| missing())?
                .ok_or_else(missing)?;
            let mut file = std::fs::File::open(&path).map_err(|_| missing())?;
            let meta = file.metadata()?;
            if !meta.is_file() || size <= 0 || meta.len() != size as u64 {
                return Err(changed());
            }
            let fingerprint = stamp(&meta);
            if fingerprint.is_some() && fingerprint == previous {
                return Ok((path, file, None));
            }
            if super::hash_reader((&mut file).take(meta.len() + 1))? != expected
                || fingerprint != stamp(&file.metadata()?)
            {
                return Err(changed());
            }
            file.rewind()?;
            Ok((path, file, fingerprint))
        })
        .await?;
        if let Some(updated) = updated {
            let current = sqlx::query(
                "UPDATE book_files SET scan_stamp = ? WHERE id = ? AND sha256 = ? AND path = ?
                AND replacement_sha256 IS NULL AND delete_scope IS NULL",
            )
            .bind(updated)
            .bind(id)
            .bind(&self.sha256)
            .bind(&self.path)
            .execute(&state.db)
            .await?;
            if current.rows_affected() != 1 {
                return Err(changed());
            }
        }
        Ok((path, file))
    }
}

impl Move {
    pub(super) async fn apply(&self, state: &AppState) -> Result<(), AppError> {
        let root = state.paths.library_root.clone();
        let old = PathBuf::from(&self.old);
        let new = self.file.path.clone();
        let digest = self.digest.clone();
        let fingerprint = blocking(move || {
            if paths::existing_library_file(&root, &old)?.is_some() {
                return Err(changed());
            }
            Ok(stamp(&verify(&root, &new, &digest)?))
        })
        .await?;
        let new = self.file.path.to_string_lossy();
        let result = sqlx::query(
            "UPDATE book_files SET path = ?, mtime = ?, scan_stamp = ?,
            replacement_sha256 = NULL, replacement_title = NULL, updated_at = unixepoch()
            WHERE id = ? AND path = ? AND sha256 = ? AND delete_scope IS NULL
            AND NOT EXISTS (SELECT 1 FROM pending_imports WHERE target_path IN (?, ?))",
        )
        .bind(new.as_ref())
        .bind(self.file.modified)
        .bind(fingerprint)
        .bind(self.id)
        .bind(&self.old)
        .bind(&self.digest)
        .bind(new.as_ref())
        .bind(&self.old)
        .execute(&state.db)
        .await?;
        if result.rows_affected() != 1 {
            return Err(changed());
        }
        Ok(())
    }
}

pub(super) async fn classify(
    state: &AppState,
    file: &ScannedFile,
) -> Result<Classification, AppError> {
    use Classification::Existing;
    let path = file.path.to_string_lossy();
    let current: Option<FileRow> = sqlx::query_as(
        "SELECT id, path, format, sha256, scan_stamp, replacement_sha256, delete_scope
         FROM book_files WHERE path = ?",
    )
    .bind(path.as_ref())
    .fetch_optional(&state.db)
    .await?;
    if current
        .as_ref()
        .is_some_and(|row| row.delete_scope.is_some())
    {
        return Ok(Existing(Outcome::Skipped));
    }
    let previous = current.as_ref().and_then(|r| r.scan_stamp.clone());
    let root = state.paths.library_root.clone();
    let target = file.path.clone();
    let size = file.size;
    let (digest, fingerprint, resolved) = blocking(move || {
        let target = paths::library_target(&root, &target, false)?;
        let meta = std::fs::metadata(&target)?;
        if meta.len() != size {
            return Err(changed());
        }
        let fingerprint = stamp(&meta);
        let digest = if previous.is_some() && previous == fingerprint {
            None
        } else {
            let digest = super::hash_file(&target)?;
            if fingerprint != stamp(&std::fs::metadata(&target)?) {
                return Err(changed());
            }
            Some(digest)
        };
        Ok((digest, fingerprint, target))
    })
    .await?;
    let Some(digest) = digest else {
        return Ok(Existing(Outcome::Skipped));
    };
    if let Some(row) = current {
        if row.sha256 == digest {
            sqlx::query(
                "UPDATE book_files SET size = ?, mtime = ?, scan_stamp = ?,
                replacement_sha256 = NULL, replacement_title = NULL, updated_at = unixepoch()
                WHERE id = ? AND path = ? AND sha256 = ? AND delete_scope IS NULL",
            )
            .bind(file.size as i64)
            .bind(file.modified)
            .bind(fingerprint)
            .bind(row.id)
            .bind(&row.path)
            .bind(&digest)
            .execute(&state.db)
            .await?;
            return Ok(Existing(Outcome::Updated));
        }
        if row.replacement_sha256.as_deref() != Some(&digest) {
            let updated = sqlx::query(
                "UPDATE book_files SET replacement_sha256 = ?,
                replacement_title = NULL, scan_stamp = NULL, updated_at = unixepoch()
                WHERE id = ? AND path = ? AND sha256 = ? AND delete_scope IS NULL",
            )
            .bind(&digest)
            .bind(row.id)
            .bind(&row.path)
            .bind(&row.sha256)
            .execute(&state.db)
            .await?;
            if updated.rows_affected() != 1 {
                return Err(changed());
            }
            if let Ok(extracted) =
                super::extract_blocking(resolved, file.format, file.path.clone()).await
            {
                let title = super::normalize_metadata(extracted.metadata, &file.path).title;
                sqlx::query(
                    "UPDATE book_files SET replacement_title = ?
                    WHERE id = ? AND replacement_sha256 = ?",
                )
                .bind(title)
                .bind(row.id)
                .bind(&digest)
                .execute(&state.db)
                .await?;
            }
        }
        return Ok(Existing(Outcome::NeedsReview));
    }

    // Acquisitions have their own verified identity and placement journal.
    if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM pending_imports WHERE target_path IN (?, ?))",
    )
    .bind(path.as_ref())
    .bind(resolved.to_string_lossy().as_ref())
    .fetch_one(&state.db)
    .await?
    {
        return Ok(Existing(Outcome::Skipped));
    }
    let duplicate: Option<FileRow> = sqlx::query_as(
        "SELECT id, path, format, sha256,
        scan_stamp, replacement_sha256, delete_scope FROM book_files WHERE sha256 = ?",
    )
    .bind(&digest)
    .fetch_optional(&state.db)
    .await?;
    if let Some(row) = duplicate {
        let root = state.paths.library_root.clone();
        let old = PathBuf::from(&row.path);
        if row.delete_scope.is_some()
            || row.format != file.format.as_str()
            || blocking(move || Ok(paths::existing_library_file(&root, &old)?.is_some())).await?
        {
            return Ok(Existing(Outcome::Duplicate));
        }
        return Ok(Existing(Outcome::Move(Move {
            id: row.id,
            old: row.path,
            file: file.clone(),
            digest,
        })));
    }
    Ok(Classification::New {
        digest,
        stamp: fingerprint,
    })
}

#[derive(Debug, Serialize, FromRow, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileIssue {
    pub file_id: i64,
    pub book_id: i64,
    pub title: String,
    pub path: String,
    pub replacement_sha256: Option<String>,
    pub replacement_title: Option<String>,
    pub delete_scope: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    pub sha256: String,
    pub action: ResolutionAction,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ResolutionAction {
    Revision,
    Separate,
}

/// Metadata extraction and writing a cover can take time. Check the input
/// again just before committing the result, outside the write transaction.
pub(super) async fn confirm_unchanged(
    state: &AppState,
    path: &Path,
    previous: Option<String>,
    digest: &str,
) -> Result<(), AppError> {
    let root = state.paths.library_root.clone();
    let target = path.to_path_buf();
    let digest = digest.to_owned();
    blocking(move || {
        let path = paths::existing_library_file(&root, &target)?.ok_or_else(changed)?;
        if previous.is_some() {
            if stamp(&std::fs::metadata(path)?) != previous {
                return Err(changed());
            }
        } else {
            verify(&root, &path, &digest)?;
        }
        Ok(())
    })
    .await
}

pub(super) async fn verified_extract(
    root: PathBuf,
    target: PathBuf,
    digest: String,
    format: BookFormat,
) -> Result<(bokhylle_library::extract::Extracted, std::fs::Metadata), AppError> {
    blocking(move || {
        let target = paths::library_target(&root, &target, false)?;
        let meta = verify(&root, &target, &digest)?;
        let extracted = bokhylle_library::extract::extract(&target, format).map_err(|_| {
            AppError::Unprocessable(
                "This file could not be read. Restore the original and scan again.".into(),
            )
        })?;
        if stamp(&meta) != stamp(&std::fs::metadata(&target)?)
            || (stamp(&meta).is_none() && super::hash_file(&target)? != digest)
        {
            return Err(changed());
        }
        Ok((extracted, meta))
    })
    .await
}

pub async fn resolve(
    state: &AppState,
    admin_id: i64,
    file_id: i64,
    request: Resolution,
) -> Result<i64, AppError> {
    let row: Option<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT f.path, f.format, f.edition_id, e.book_id FROM book_files f
        JOIN editions e ON e.id = f.edition_id WHERE f.id = ? AND f.replacement_sha256 = ?
        AND f.delete_scope IS NULL",
    )
    .bind(file_id)
    .bind(&request.sha256)
    .fetch_optional(&state.db)
    .await?;
    let (path, format, edition_id, original_id) = row.ok_or_else(changed)?;
    let format = BookFormat::from_extension(&format).ok_or_else(changed)?;
    let digest = request.sha256;
    let (extracted, meta) = verified_extract(
        state.paths.library_root.clone(),
        PathBuf::from(&path),
        digest.clone(),
        format,
    )
    .await?;
    let mut metadata = super::normalize_metadata(extracted.metadata, Path::new(&path));
    let origin = ExtractedOrigin {
        format: format.as_str(),
        key: &digest,
        filename_title: metadata.title_from_filename,
        filename_authors: metadata.authors_from_filename,
    };
    let cover = super::store_cover(state, extracted.cover).await?;
    confirm_unchanged(state, Path::new(&path), stamp(&meta), &digest).await?;
    let mut tx = state
        .db
        .begin_with(sqlx::AssertSqlSafe("BEGIN IMMEDIATE".to_string()))
        .await?;
    if reserved(&mut tx, &path).await?
        || sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM book_files WHERE sha256 = ?)")
            .bind(&digest)
            .fetch_one(&mut *tx)
            .await?
    {
        return Err(AppError::Conflict(
            "This file is already indexed or being imported. Restore the original and scan again."
                .into(),
        ));
    }
    let owned: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM book_files f
        JOIN editions e ON e.id = f.edition_id WHERE f.id = ? AND f.path = ?
        AND f.replacement_sha256 = ? AND f.edition_id = ? AND e.book_id = ? AND f.delete_scope IS NULL)")
        .bind(file_id).bind(&path).bind(&digest).bind(edition_id).bind(original_id)
        .fetch_one(&mut *tx).await?;
    if !owned {
        return Err(changed());
    }
    if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM deliveries WHERE file_id = ? AND status = 'PENDING')",
    )
    .bind(file_id)
    .fetch_one(&mut *tx)
    .await?
    {
        return Err(AppError::Conflict(
            "Wait for the current delivery to finish before replacing this file.".into(),
        ));
    }
    crate::import_pipeline::retire_file(&mut tx, file_id, "replacement").await?;
    let book_id = match request.action {
        ResolutionAction::Revision => {
            // An explicit choice alone cannot attach another work to children's shelves.
            if metadata.title_from_filename
                || super::identify_book(&mut tx, &metadata).await? != Some(original_id)
            {
                return Err(AppError::Conflict("The embedded identity does not match this book. Index it separately or restore the original.".into()));
            }
            super::merge_book_metadata(&mut tx, original_id, &metadata, &origin).await?;
            super::update_edition(&mut tx, edition_id, &metadata, &origin).await?;
            sqlx::query("DELETE FROM kosync_documents WHERE book_file_id = ?")
                .bind(file_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE reading_progress SET book_file_id = NULL, book_id = NULL WHERE book_file_id = ?")
                .bind(file_id).execute(&mut *tx).await?;
            sqlx::query("UPDATE book_files SET sha256 = ?, size = ?, mtime = NULL, scan_stamp = NULL,
                         replacement_sha256 = NULL, replacement_title = NULL, updated_at = unixepoch()
                         WHERE id = ?").bind(&digest).bind(meta.len() as i64).bind(file_id).execute(&mut *tx).await?;
            original_id
        }
        ResolutionAction::Separate => {
            // Never attach an ISBN collision to another book's edition or reuse
            // the previous file ID. The new book is private to the reviewer.
            let (ten, thirteen) = super::isbn_forms(metadata.isbn.as_deref());
            if sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM editions WHERE isbn10 = ? OR isbn13 = ?)",
            )
            .bind(ten)
            .bind(thirteen)
            .fetch_one(&mut *tx)
            .await?
            {
                metadata.isbn = None;
            }
            let id = super::create_book(&mut tx, &metadata, &origin).await?;
            let edition =
                super::identify_or_create_edition(&mut tx, id, &metadata, &origin).await?;
            sqlx::query("UPDATE books SET sharing_managed = 1 WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO book_access (user_id, book_id, sharing, is_owner) VALUES (?, ?, 'private', 1)")
                .bind(admin_id).bind(id).execute(&mut *tx).await?;
            crate::user_books::add_tx(&mut tx, admin_id, id, "manual").await?;
            let new_id: i64 = sqlx::query_scalar("SELECT max(id) + 1 FROM book_files")
                .fetch_one(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM book_files WHERE id = ?")
                .bind(file_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO book_files(id, edition_id, path, format, size, sha256)
                VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(new_id)
            .bind(edition)
            .bind(&path)
            .bind(format.as_str())
            .bind(meta.len() as i64)
            .bind(&digest)
            .execute(&mut *tx)
            .await?;
            id
        }
    };
    if let Some(cover) = cover {
        super::metadata_fields::automatic(
            &mut tx,
            super::Scope::Book(book_id),
            super::Field::Cover,
            serde_json::json!(cover),
            format.as_str(),
            Some(&digest),
            true,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(book_id)
}
