//! A scan deliberately skips unchanged files. Revisit only series metadata
//! whose current value can be attributed to one exact, available EPUB.
use bokhylle_core::BookFormat;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Executor, Sqlite};

use super::{reconcile, refresh_fts};
use crate::{AppState, error::AppError};

const BATCH: i64 = 16;

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PreviewQuery {
    #[serde(default)]
    pub after: i64,
}

#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesPreview {
    changes: Vec<SeriesRepair>,
    checked: usize,
    unreadable: usize,
    next_after: Option<i64>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplySeriesRepair {
    book_id: i64,
    version: String,
}

#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesRepair {
    book_id: i64,
    title: String,
    version: String,
    before: SeriesValues,
    after: SeriesValues,
}

#[derive(Serialize, PartialEq, schemars::JsonSchema)]
pub struct SeriesValues {
    name: Option<String>,
    number: Option<String>,
}

#[derive(sqlx::FromRow, PartialEq)]
struct Candidate {
    book_id: i64,
    title: String,
    file_id: i64,
    path: String,
    sha256: String,
    series: Option<String>,
    series_number: Option<String>,
}

// The pair must belong to the same file. Leave legacy records with no known
// source, renamed groups and even partially locked pairs for manual editing.
async fn candidates<'e>(
    db: impl Executor<'e, Database = Sqlite>,
    after: i64,
    through: i64,
) -> Result<Vec<Candidate>, AppError> {
    Ok(sqlx::query_as(
        "SELECT b.id AS book_id, b.title, f.id AS file_id, f.path, f.sha256, b.series, b.series_number
         FROM books b
         LEFT JOIN book_metadata_fields s ON s.book_id = b.id AND s.field = 'series'
         LEFT JOIN book_metadata_fields n ON n.book_id = b.id AND n.field = 'seriesNumber'
         JOIN available_book_files f ON f.sha256 = coalesce(s.source_key, n.source_key)
         JOIN editions e ON e.id = f.edition_id AND e.book_id = b.id
         LEFT JOIN series g ON g.id = b.series_id
         WHERE b.id > ? AND b.id <= ? AND f.format = 'epub' AND b.series_link_locked = 0
           AND (b.series IS NOT NULL OR b.series_number IS NOT NULL)
           AND (b.series_id IS NULL OR (g.auto_key = trim(b.series) AND g.name = g.auto_key))
           AND ((s.book_id IS NULL AND b.series IS NULL)
                OR (s.manual = 0 AND s.source = 'epub' AND s.source_key = f.sha256
                    AND json_extract(s.automatic_value, '$') IS b.series))
           AND ((n.book_id IS NULL AND b.series_number IS NULL)
                OR (n.manual = 0 AND n.source = 'epub' AND n.source_key = f.sha256
                    AND json_extract(n.automatic_value, '$') IS b.series_number))
           AND NOT EXISTS (SELECT 1 FROM pending_imports p WHERE p.target_path = f.path)
         ORDER BY b.id LIMIT ?"
    ).bind(after).bind(through).bind(BATCH + 1).fetch_all(db).await?)
}

impl Candidate {
    async fn compare(&self, state: &AppState) -> Result<Option<SeriesRepair>, AppError> {
        let (extracted, _) = reconcile::verified_extract(
            state.paths.library_root.clone(),
            self.path.clone().into(),
            self.sha256.clone(),
            BookFormat::Epub,
        )
        .await?;
        let before = SeriesValues {
            name: self.series.clone(),
            number: self.series_number.clone(),
        };
        let after = SeriesValues {
            name: extracted.metadata.series,
            number: extracted.metadata.series_number,
        };
        Ok((before != after).then(|| SeriesRepair {
            book_id: self.book_id,
            title: self.title.clone(),
            version: hex::encode(Sha256::digest(
                serde_json::json!([
                    self.book_id,
                    self.title,
                    self.file_id,
                    self.sha256,
                    before,
                    after
                ])
                .to_string(),
            )),
            before,
            after,
        }))
    }
}

pub async fn preview(state: &AppState, query: PreviewQuery) -> Result<SeriesPreview, AppError> {
    let mut batch = candidates(&state.db, query.after.max(0), i64::MAX).await?;
    let next_after = if batch.len() > BATCH as usize {
        batch.pop();
        batch.last().map(|row| row.book_id)
    } else {
        None
    };
    let mut page = SeriesPreview {
        checked: batch.len(),
        changes: Vec::new(),
        unreadable: 0,
        next_after,
    };
    for row in batch {
        match row.compare(state).await {
            Ok(Some(change)) => page.changes.push(change),
            Ok(None) => {}
            Err(_) => page.unreadable += 1,
        }
    }
    Ok(page)
}

fn changed() -> AppError {
    AppError::Conflict("The file or its series has changed. Preview the corrections again.".into())
}

pub async fn apply(state: &AppState, request: ApplySeriesRepair) -> Result<(), AppError> {
    let id = request.book_id;
    let previous = id.saturating_sub(1);
    let row = candidates(&state.db, previous, id)
        .await?
        .pop()
        .ok_or_else(changed)?;
    // Never write client-supplied metadata. Confirm the administrator saw
    // this exact correction and that both the source and locks still match.
    let change = row
        .compare(state)
        .await
        .map_err(|_| changed())?
        .ok_or_else(changed)?;
    if change.version != request.version {
        return Err(changed());
    }

    let mut tx = state
        .db
        .begin_with(sqlx::AssertSqlSafe("BEGIN IMMEDIATE".to_owned()))
        .await?;
    if candidates(&mut *tx, previous, id).await?.pop().as_ref() != Some(&row) {
        return Err(changed());
    }
    // Set both to NULL in the same update so the normal series triggers can
    // create the new grouping and derive its numeric order, if any.
    sqlx::query(
        "UPDATE books SET series = ?, series_number = ?, series_id = NULL,
         series_sort_order = NULL, updated_at = unixepoch() WHERE id = ?",
    )
    .bind(&change.after.name)
    .bind(&change.after.number)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    for (field, value) in [
        ("series", &change.after.name),
        ("seriesNumber", &change.after.number),
    ] {
        sqlx::query(
            "INSERT INTO book_metadata_fields (book_id, field, automatic_value, source, source_key)
             VALUES (?, ?, json_quote(?), 'epub', ?)
             ON CONFLICT(book_id, field) DO UPDATE SET automatic_value = excluded.automatic_value,
                 source = excluded.source, source_key = excluded.source_key, updated_at = unixepoch()"
        ).bind(id).bind(field).bind(value).bind(&row.sha256).execute(&mut *tx).await?;
    }
    refresh_fts(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}
