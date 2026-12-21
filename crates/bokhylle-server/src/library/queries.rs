use std::collections::{HashMap, HashSet};

use serde::Serialize;
use sqlx::{FromRow, QueryBuilder, Sqlite, SqlitePool};

use super::metadata_fields::{self, MetadataSource, Scope};
use crate::error::AppError;
use crate::library::relevance::TOPIC_MAP;
use crate::library::{relevance, subjects};
use crate::services::sharing;

const OWNED_FILTER: &str = "WHERE EXISTS (
    SELECT 1 FROM available_book_files f
    JOIN editions e ON e.id = f.edition_id
    WHERE e.book_id = b.id
)";

const BOOK_SELECT: &str = "SELECT b.id, b.title, b.language,
       CASE WHEN b.series_id IS NOT NULL
            THEN (SELECT s.name FROM series s WHERE s.id = b.series_id)
            WHEN b.series_link_locked = 1 THEN NULL ELSE b.series END AS series,
       b.series_number,
       b.series_id, b.series_sort_order, b.publication_kind,
       (b.cover_path IS NOT NULL) AS has_cover,
       (b.description IS NOT NULL AND length(trim(b.description)) > 120) AS has_description,
       b.rating,
       b.rating_count,
       b.rating_source,
       b.created_at,
       COALESCE((
           SELECT group_concat(a.name, ', ')
           FROM book_authors ba
           JOIN authors a ON a.id = ba.author_id
           WHERE ba.book_id = b.id
       ), '') AS authors
FROM books b";

#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BookSummary {
    pub id: i64,
    pub title: String,
    pub authors: Vec<String>,
    pub language: Option<String>,
    pub series: Option<String>,
    pub series_number: Option<String>,
    pub series_id: Option<i64>,
    pub series_sort_order: Option<f64>,
    pub publication_kind: String,
    pub has_cover: bool,
    pub has_description: bool,
    pub rating: Option<f64>,
    pub rating_count: Option<i64>,
    pub rating_source: Option<String>,
    pub added_at: i64,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EditionDetail {
    pub metadata_sources: Vec<MetadataSource>,
    pub id: i64,
    pub title: String,
    pub language: Option<String>,
    pub publication_year: Option<i64>,
    pub isbn10: Option<String>,
    pub isbn13: Option<String>,
    pub publisher: Option<String>,
    pub unknown: bool,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileDetail {
    pub id: i64,
    pub edition_id: i64,
    pub format: String,
    pub size: i64,
    pub filename: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SubjectName {
    pub name: String,
    pub normalized: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthorRef {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BookDetail {
    pub metadata_sources: Vec<MetadataSource>,
    pub id: i64,
    pub title: String,
    pub authors: Vec<String>,
    /// Durable author identities for linking; `authors` stays the display
    /// names for every existing consumer.
    pub author_refs: Vec<AuthorRef>,
    pub language: Option<String>,
    /// Catalogue availability; this is separate from the language of a file.
    pub available_languages: Vec<String>,
    pub series: Option<String>,
    pub legacy_series_text: Option<String>,
    pub series_number: Option<String>,
    pub series_id: Option<i64>,
    pub series_sort_order: Option<f64>,
    pub publication_kind: String,
    pub reading_direction: Option<String>,
    pub has_cover: bool,
    pub added_at: i64,
    pub rating: Option<f64>,
    pub rating_count: Option<i64>,
    pub rating_source: Option<String>,
    pub description: Option<String>,
    pub publication_year: Option<i64>,
    pub sharing: Option<sharing::BookSharing>,
    pub sharing_managed: bool,
    pub shared_in_household: bool,
    pub on_shelf: bool,
    pub preference: Option<String>,
    /// The viewer's last browser EPUB, populated by the book service.
    pub browser_file_id: Option<i64>,
    pub subjects: Vec<SubjectName>,
    pub editions: Vec<EditionDetail>,
    pub files: Vec<FileDetail>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthorSummary {
    pub id: i64,
    pub name: String,
    pub book_count: i64,
    pub following: bool,
    pub auto_acquire: bool,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthorDetail {
    pub id: i64,
    pub name: String,
    pub books: Vec<BookSummary>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BookPage {
    pub items: Vec<BookSummary>,
    pub total: i64,
    pub letters: Vec<String>,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesSummary {
    pub id: i64,
    pub name: String,
    pub sort_name: Option<String>,
    pub default_reading_direction: Option<String>,
    pub volume_count: i64,
    pub cover_book_id: i64,
    pub added_at: i64,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum ComicTile {
    Series(SeriesSummary),
    Book(BookSummary),
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ComicShelfPage {
    pub items: Vec<ComicTile>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesDetail {
    pub id: i64,
    pub name: String,
    pub sort_name: Option<String>,
    pub default_reading_direction: Option<String>,
    pub volumes: Vec<BookSummary>,
    pub reading: SeriesReading,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesReading {
    pub finished_book_ids: Vec<i64>,
    pub current: Option<SeriesCurrent>,
    pub next_book_id: Option<i64>,
    pub missing_next_volume: Option<i64>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesCurrent {
    pub book_id: i64,
    pub browser_file_id: Option<i64>,
    pub percentage: f64,
}

#[derive(FromRow)]
struct ComicTileRow {
    tile_type: String,
    item_id: i64,
    added_at: i64,
    volume_count: i64,
    cover_book_id: i64,
}

pub async fn comic_shelf_visible(
    pool: &SqlitePool,
    mine: Option<i64>,
    viewer_id: i64,
    sort: &str,
    page: i64,
    page_size: i64,
) -> Result<ComicShelfPage, AppError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let scope = if mine.is_some() {
        "AND EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1)"
    } else {
        ""
    };
    let visibility = sharing::predicate("b.id", viewer_id);
    let tiles = format!(
        "WITH eligible AS (
            SELECT b.id, b.series_id, b.created_at, b.normalized_title FROM books b
            WHERE b.publication_kind IN ('comic', 'manga')
              AND {} {scope} AND {visibility}
         ), tiles AS (
            SELECT 'series' AS tile_type, series_id AS item_id,
                   MAX(created_at) AS added_at, COUNT(*) AS volume_count,
                   MAX(id) AS cover_book_id,
                   (SELECT lower(coalesce(s.sort_name, s.name)) FROM series s WHERE s.id = series_id) AS sort_title
            FROM eligible WHERE series_id IS NOT NULL GROUP BY series_id
            UNION ALL
            SELECT 'book', id, created_at, 1, id, normalized_title
            FROM eligible WHERE series_id IS NULL
         )",
        OWNED_FILTER.trim_start_matches("WHERE ")
    );
    let count_sql = format!("{tiles} SELECT count(*) FROM tiles");
    let mut count_query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_sql));
    if let Some(user_id) = mine {
        count_query = count_query.bind(user_id);
    }
    let total = count_query.fetch_one(pool).await?;
    let rows_sql = format!(
        "{tiles} SELECT tile_type, item_id, added_at, volume_count, cover_book_id
         FROM tiles ORDER BY {} LIMIT ? OFFSET ?",
        if sort == "title" {
            "sort_title COLLATE NOCASE, item_id"
        } else {
            "added_at DESC, tile_type, item_id"
        }
    );
    let mut rows_query = sqlx::query_as::<_, ComicTileRow>(sqlx::AssertSqlSafe(rows_sql));
    if let Some(user_id) = mine {
        rows_query = rows_query.bind(user_id);
    }
    let rows = rows_query
        .bind(page_size)
        .bind((page - 1) * page_size)
        .fetch_all(pool)
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        if row.tile_type == "series" {
            let series: (String, Option<String>, Option<String>) = sqlx::query_as(
                "SELECT name, sort_name, default_reading_direction FROM series WHERE id = ?",
            )
            .bind(row.item_id)
            .fetch_one(pool)
            .await?;
            items.push(ComicTile::Series(SeriesSummary {
                id: row.item_id,
                name: series.0,
                sort_name: series.1,
                default_reading_direction: series.2,
                volume_count: row.volume_count,
                cover_book_id: row.cover_book_id,
                added_at: row.added_at,
            }));
        } else {
            let sql = format!("{BOOK_SELECT} WHERE b.id = ?");
            let book: BookRow = sqlx::query_as(sqlx::AssertSqlSafe(sql))
                .bind(row.item_id)
                .fetch_one(pool)
                .await?;
            items.push(ComicTile::Book(book.into_summary()));
        }
    }
    Ok(ComicShelfPage {
        items,
        total,
        page,
        page_size,
    })
}

pub async fn comic_series(
    pool: &SqlitePool,
    id: i64,
    mine: Option<i64>,
    reader_user_id: i64,
) -> Result<Option<SeriesDetail>, AppError> {
    let series: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT name, sort_name, default_reading_direction FROM series WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some((name, sort_name, default_reading_direction)) = series else {
        return Ok(None);
    };
    let visibility = sharing::predicate("b.id", reader_user_id);
    let scope = if mine.is_some() {
        "AND EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1)"
    } else {
        ""
    };
    let sql = format!(
        "{BOOK_SELECT} WHERE b.series_id = ? AND b.publication_kind IN ('comic', 'manga')
         AND {} {scope} AND {visibility}
         ORDER BY b.series_sort_order IS NULL, b.series_sort_order,
                  b.normalized_title, b.id",
        OWNED_FILTER.trim_start_matches("WHERE ")
    );
    let mut query = sqlx::query_as::<_, BookRow>(sqlx::AssertSqlSafe(sql)).bind(id);
    if let Some(user_id) = mine {
        query = query.bind(user_id);
    }
    let volumes: Vec<BookSummary> = query
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(BookRow::into_summary)
        .collect();
    if volumes.is_empty() {
        return Ok(None);
    }
    let reading = series_reading(pool, Some(id), None, reader_user_id, &volumes).await?;
    Ok(Some(SeriesDetail {
        id,
        name,
        sort_name,
        default_reading_direction,
        volumes,
        reading,
    }))
}

pub(crate) async fn series_reading(
    pool: &SqlitePool,
    series_id: Option<i64>,
    series_name: Option<&str>,
    user_id: i64,
    volumes: &[BookSummary],
) -> Result<SeriesReading, AppError> {
    let visible: HashSet<i64> = volumes.iter().map(|volume| volume.id).collect();
    let completed: Vec<i64> = sqlx::query_scalar(
        "SELECT c.book_id FROM user_book_completions c
         JOIN books b ON b.id = c.book_id
         WHERE c.user_id = ? AND (b.series_id = ? OR (? IS NULL AND b.series_id IS NULL AND b.series_link_locked=0 AND lower(trim(b.series)) = ?))",
    )
    .bind(user_id)
    .bind(series_id)
    .bind(series_id)
    .bind(series_name)
    .fetch_all(pool)
    .await?;
    let finished: HashSet<i64> = completed
        .into_iter()
        .filter(|id| visible.contains(id))
        .collect();
    let mut finished_book_ids: Vec<i64> = finished.iter().copied().collect();
    finished_book_ids.sort_unstable();

    // Read from the complete series, rather than the global Continue reading
    // rail. A busy household can easily push a volume past that rail's limit.
    let activity: Vec<(i64, Option<i64>, f64)> = sqlx::query_as(
        "SELECT activity.book_id, activity.browser_file_id, activity.percentage
         FROM (
             SELECT e.book_id, p.book_file_id AS browser_file_id,
                    p.percentage, p.updated_at, 0 AS source_rank
             FROM browser_reading_positions p
             JOIN available_book_files f ON f.id = p.book_file_id AND f.sha256 = p.sha256
             JOIN editions e ON e.id = f.edition_id
             WHERE p.user_id = ? AND p.completed = 0 AND p.percentage > 0
             UNION ALL
             SELECT rp.book_id, NULL, rp.percentage, rp.updated_at, 1
             FROM reading_progress rp
             WHERE rp.user_id = ? AND rp.source != 'bokhylle'
               AND rp.book_id IS NOT NULL AND rp.percentage > 0
         ) activity
         JOIN books b ON b.id = activity.book_id
         WHERE (b.series_id = ? OR (? IS NULL AND b.series_id IS NULL AND b.series_link_locked=0 AND lower(trim(b.series)) = ?))
         ORDER BY activity.updated_at DESC, activity.source_rank",
    )
    .bind(user_id)
    .bind(user_id)
    .bind(series_id)
    .bind(series_id)
    .bind(series_name)
    .fetch_all(pool)
    .await?;
    let current = activity
        .into_iter()
        .find(|(book_id, _, _)| visible.contains(book_id) && !finished.contains(book_id))
        .map(|(book_id, browser_file_id, percentage)| SeriesCurrent {
            book_id,
            browser_file_id,
            percentage,
        });

    // Specials and fractional issues do not establish a successor. A regular
    // volume needs an unambiguous positive integer order and matching label.
    let mut numbered: HashMap<i64, Vec<i64>> = HashMap::new();
    for volume in volumes {
        if let Some(label) = &volume.series_number
            && let Ok(number) = label.trim().parse::<i64>()
            && number > 0
            && volume
                .series_sort_order
                .is_none_or(|order| order == number as f64)
        {
            numbered.entry(number).or_default().push(volume.id);
        }
    }
    let highest_finished = numbered
        .iter()
        .filter(|(_, ids)| ids.len() == 1 && finished.contains(&ids[0]))
        .map(|(number, _)| *number)
        .max();
    let mut next_book_id = None;
    let mut missing_next_volume = None;
    if let Some(next_number) = highest_finished.and_then(|number| number.checked_add(1)) {
        match numbered.get(&next_number) {
            Some(ids) if ids.len() == 1 && !finished.contains(&ids[0]) => {
                next_book_id = Some(ids[0]);
            }
            None if numbered.keys().any(|number| *number > next_number) => {
                missing_next_volume = Some(next_number);
            }
            _ => {}
        }
    }
    Ok(SeriesReading {
        finished_book_ids,
        current,
        next_book_id,
        missing_next_volume,
    })
}

#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeriesContinuation {
    pub series_id: Option<i64>,
    pub series_name: String,
    pub book: Option<BookSummary>,
    pub missing_volume: Option<i64>,
    pub readable: bool,
}

pub async fn home_series(
    pool: &SqlitePool,
    user_id: i64,
    child: bool,
) -> Result<Vec<SeriesContinuation>, AppError> {
    let visibility = sharing::predicate("b.id", user_id);
    let groups: Vec<(Option<i64>,String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT b.series_id,COALESCE(s.name,b.series) FROM user_book_completions c
         JOIN books b ON b.id=c.book_id LEFT JOIN series s ON s.id=b.series_id
         WHERE c.user_id=? AND COALESCE(s.name,b.series) IS NOT NULL AND (b.series_id IS NOT NULL OR b.series_link_locked=0) AND {visibility}
           AND (?=0 OR EXISTS(SELECT 1 FROM user_books u WHERE u.user_id=c.user_id AND u.book_id=b.id AND u.on_shelf=1))
         GROUP BY b.series_id,lower(trim(COALESCE(s.name,b.series))) ORDER BY MAX(c.completed_at) DESC LIMIT 24"
    ))).bind(user_id).bind(child).fetch_all(pool).await?;
    let mut result = Vec::new();
    let preferred = serde_json::to_string(&relevance::preferred_languages(pool, user_id).await?)
        .expect("languages serialize");
    for (id, name) in groups {
        let normalized_name = name.trim().to_lowercase();
        // Eligibility affects the successor, not the completed anchor. Filtering
        // out anchors before ordering would lose the reader's place.
        let sql = format!("{BOOK_SELECT} WHERE (b.series_id=? OR (? IS NULL AND b.series_id IS NULL AND b.series_link_locked=0 AND lower(trim(b.series))=?))
            AND {visibility} AND (?=0 OR EXISTS(SELECT 1 FROM user_books u WHERE u.user_id=? AND u.book_id=b.id AND u.on_shelf=1))");
        let volumes: Vec<BookSummary> = sqlx::query_as::<_, BookRow>(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .bind(id)
            .bind(&normalized_name)
            .bind(child)
            .bind(user_id)
            .fetch_all(pool)
            .await?
            .into_iter()
            .map(BookRow::into_summary)
            .collect();
        let reading = series_reading(pool, id, Some(&normalized_name), user_id, &volumes).await?;
        if reading.current.is_some() {
            continue;
        }
        if let Some(next_id) = reading.next_book_id {
            let eligible: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "WITH viewer(id) AS (SELECT ?),preferred(language) AS (SELECT lower(value) FROM json_each(?)), {TOPIC_MAP}
                 SELECT EXISTS(SELECT 1 FROM books b WHERE b.id=? {} {})",relevance::EXCLUSIONS,relevance::LANGUAGE_FILTER
            ))).bind(user_id).bind(&preferred).bind(next_id).fetch_one(pool).await?;
            if !eligible {
                continue;
            }
            let readable = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM editions e JOIN available_book_files f ON f.edition_id=e.id WHERE e.book_id=?)")
                .bind(next_id).fetch_one(pool).await?;
            result.push(SeriesContinuation {
                series_id: id,
                series_name: name,
                book: volumes.into_iter().find(|b| b.id == next_id),
                missing_volume: None,
                readable,
            });
        } else if !child && reading.missing_next_volume.is_some() {
            result.push(SeriesContinuation {
                series_id: id,
                series_name: name,
                book: None,
                missing_volume: reading.missing_next_volume,
                readable: false,
            });
        }
        if result.len() == 8 {
            break;
        }
    }
    Ok(result)
}

#[derive(FromRow)]
struct EditionRow {
    id: i64,
    title: String,
    language: Option<String>,
    publication_year: Option<i64>,
    isbn10: Option<String>,
    isbn13: Option<String>,
    publisher: Option<String>,
    is_unknown: i64,
    provider: Option<String>,
    provider_key: Option<String>,
}

#[derive(FromRow)]
struct BookRow {
    id: i64,
    title: String,
    language: Option<String>,
    series: Option<String>,
    series_number: Option<String>,
    series_id: Option<i64>,
    series_sort_order: Option<f64>,
    publication_kind: String,
    has_cover: i64,
    has_description: i64,
    rating: Option<f64>,
    rating_count: Option<i64>,
    rating_source: Option<String>,
    created_at: i64,
    authors: String,
}

#[derive(FromRow)]
struct ProgressRow {
    id: i64,
    title: String,
    language: Option<String>,
    series: Option<String>,
    series_number: Option<String>,
    series_id: Option<i64>,
    series_sort_order: Option<f64>,
    publication_kind: String,
    has_cover: i64,
    has_description: i64,
    rating: Option<f64>,
    rating_count: Option<i64>,
    rating_source: Option<String>,
    created_at: i64,
    authors: String,
    percentage: f64,
    updated_at: i64,
    source: String,
    browser_file_id: Option<i64>,
    browser_percentage: Option<f64>,
    resume_file_id: Option<i64>,
    epub_file_id: Option<i64>,
}

impl ProgressRow {
    fn into_progress(self) -> ReadingProgress {
        let book = BookRow {
            id: self.id,
            title: self.title,
            language: self.language,
            series: self.series,
            series_number: self.series_number,
            series_id: self.series_id,
            series_sort_order: self.series_sort_order,
            publication_kind: self.publication_kind,
            has_cover: self.has_cover,
            has_description: self.has_description,
            rating: self.rating,
            rating_count: self.rating_count,
            rating_source: self.rating_source,
            created_at: self.created_at,
            authors: self.authors,
        };
        ReadingProgress {
            book: book.into_summary(),
            percentage: self.percentage,
            updated_at: self.updated_at,
            source: self.source,
            browser_file_id: self.browser_file_id,
            browser_percentage: self.browser_percentage,
            resume_file_id: self.resume_file_id,
            epub_file_id: self.epub_file_id,
        }
    }
}

impl BookRow {
    fn into_summary(self) -> BookSummary {
        BookSummary {
            id: self.id,
            title: self.title,
            authors: split_authors(&self.authors),
            language: self.language,
            series: self.series,
            series_number: self.series_number,
            series_id: self.series_id,
            series_sort_order: self.series_sort_order,
            publication_kind: self.publication_kind,
            has_cover: self.has_cover != 0,
            has_description: self.has_description != 0,
            rating: self.rating,
            rating_count: self.rating_count,
            rating_source: self.rating_source,
            added_at: self.created_at,
        }
    }
}

fn split_authors(authors: &str) -> Vec<String> {
    authors
        .split(", ")
        .map(str::trim)
        .filter(|author| !author.is_empty())
        .map(str::to_string)
        .collect()
}

#[derive(Debug, Default, Clone)]
pub struct BookFilters {
    pub viewer_id: Option<i64>,
    pub mine: Option<i64>,
    pub kind: Option<String>,
    pub format: Option<String>,
    pub language: Option<String>,
    pub series: Option<String>,
    pub subject: Option<String>,
    pub collection: Option<i64>,
    pub letter: Option<String>,
    pub missing: Option<String>,
}

impl BookFilters {
    fn push_predicates(&self, query: &mut QueryBuilder<Sqlite>, author_sort: bool, prefix: &str) {
        query
            .push(prefix)
            .push(OWNED_FILTER.trim_start_matches("WHERE "));

        query.push(" AND ").push(sharing::predicate(
            "b.id",
            self.viewer_id.or(self.mine).unwrap_or(-1),
        ));
        if let Some(mine) = self.mine {
            query.push(
                " AND EXISTS (
                    SELECT 1 FROM user_books ub
                    WHERE ub.book_id = b.id AND ub.user_id = ",
            );
            query.push_bind(mine).push(" AND ub.on_shelf = 1)");
        }
        if let Some(kind) = &self.kind {
            match kind.as_str() {
                "books" => query.push(" AND b.publication_kind IN ('book', 'unknown')"),
                "comics" => query.push(" AND b.publication_kind IN ('comic', 'manga')"),
                _ => query
                    .push(" AND b.publication_kind = ")
                    .push_bind(kind.clone()),
            };
        }
        if let Some(format) = &self.format {
            query.push(
                " AND EXISTS (
                    SELECT 1 FROM available_book_files f2
                    JOIN editions e2 ON e2.id = f2.edition_id
                    WHERE e2.book_id = b.id AND f2.format = ",
            );
            query.push_bind(format.clone()).push(')');
        }
        if let Some(language) = &self.language {
            query.push(" AND b.language = ").push_bind(language.clone());
        }
        if let Some(series) = &self.series {
            query
                .push(
                    " AND (CASE WHEN b.series_id IS NOT NULL
                    THEN (SELECT s.name FROM series s WHERE s.id = b.series_id)
                    WHEN b.series_link_locked = 1 THEN NULL ELSE b.series END) = ",
                )
                .push_bind(series.clone());
        }
        if let Some(subject) = &self.subject {
            query.push(
                " AND EXISTS (
                    SELECT 1 FROM book_subjects bs2
                    JOIN subjects s2 ON s2.id = bs2.subject_id
                    JOIN subject_concepts topic ON topic.normalized_name=s2.normalized_name
                    WHERE bs2.book_id = b.id AND topic.concept = ",
            );
            query
                .push_bind(subjects::concept(&subjects::normalized(subject)).to_string())
                .push(')');
        }
        if let Some(missing) = &self.missing {
            query.push(" AND ").push(match missing.as_str() {
                "cover" => "b.cover_path IS NULL",
                "description" => {
                    "NOT (b.description IS NOT NULL AND length(trim(b.description)) > 120)"
                }
                _ => "coalesce(trim(b.language), '') = ''",
            });
        }
        if let Some(collection) = self.collection {
            query.push(
                " AND EXISTS (
                    SELECT 1 FROM collection_books cb
                    WHERE cb.book_id = b.id AND cb.collection_id = ",
            );
            query.push_bind(collection).push(')');
        }
        if let Some(letter) = &self.letter {
            // The letter index follows the active sort: books by title, or
            // authors by name when browsing by author.
            if author_sort {
                query.push(
                    " AND EXISTS (
                        SELECT 1 FROM book_authors ba2
                        JOIN authors a2 ON a2.id = ba2.author_id
                        WHERE ba2.book_id = b.id
                          AND substr(a2.normalized_name, 1, 1) = ",
                );
                query.push_bind(letter.clone()).push(')');
            } else {
                query
                    .push(" AND substr(b.normalized_title, 1, 1) = ")
                    .push_bind(letter.clone());
            }
        }
    }
}

pub async fn list_books(
    pool: &SqlitePool,
    sort: &str,
    page: i64,
    page_size: i64,
    filters: &BookFilters,
) -> Result<BookPage, AppError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let offset = (page - 1).saturating_mul(page_size);

    let order = match sort {
        "title" => "b.normalized_title ASC, b.id ASC",
        "author" => "authors ASC, b.normalized_title ASC, b.id ASC",
        _ => "b.created_at DESC, b.id DESC",
    };

    let mut rows_query = QueryBuilder::<Sqlite>::new(BOOK_SELECT);
    filters.push_predicates(&mut rows_query, sort == "author", " WHERE ");
    rows_query.push(" ORDER BY ").push(order).push(" LIMIT ");
    rows_query
        .push_bind(page_size)
        .push(" OFFSET ")
        .push_bind(offset);
    let rows: Vec<BookRow> = rows_query.build_query_as().fetch_all(pool).await?;

    let mut total_query = QueryBuilder::<Sqlite>::new("SELECT count(*) FROM books b");
    filters.push_predicates(&mut total_query, sort == "author", " WHERE ");
    let total: i64 = total_query.build_query_scalar().fetch_one(pool).await?;

    Ok(BookPage {
        items: rows.into_iter().map(BookRow::into_summary).collect(),
        total,
        letters: Vec::new(),
        page,
        page_size,
    })
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FacetValue {
    pub value: String,
    pub count: i64,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SubjectFacet {
    pub aliases: Vec<String>,
    pub name: String,
    pub normalized: String,
    pub count: i64,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BookFacets {
    pub formats: Vec<FacetValue>,
    pub publication_kinds: Vec<FacetValue>,
    pub languages: Vec<FacetValue>,
    pub series: Vec<FacetValue>,
    pub subjects: Vec<SubjectFacet>,
}

pub async fn books_in_collection_visible(
    pool: &SqlitePool,
    collection_id: i64,
    viewer_id: i64,
) -> Result<Vec<BookSummary>, AppError> {
    let visibility = sharing::predicate("b.id", viewer_id);
    let sql = format!(
        "{BOOK_SELECT}
         WHERE EXISTS (
             SELECT 1 FROM collection_books cb
             WHERE cb.book_id = b.id AND cb.collection_id = ?
         )
         AND {visibility}
         ORDER BY b.normalized_title ASC, b.id ASC"
    );
    let rows: Vec<BookRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(collection_id)
        .fetch_all(pool)
        .await?;

    Ok(rows.into_iter().map(BookRow::into_summary).collect())
}

pub async fn book_facets_visible(
    pool: &SqlitePool,
    mine: Option<i64>,
    viewer_id: i64,
) -> Result<BookFacets, AppError> {
    // Facet counts follow the shelf scope, or they would advertise household
    // totals next to a personal list.
    let scope = format!(
        "AND (? IS NULL OR EXISTS (
             SELECT 1 FROM user_books ub
             WHERE ub.book_id = {{column}} AND ub.user_id = ? AND ub.on_shelf = 1
         )) AND {}",
        sharing::predicate("{column}", viewer_id)
    );

    let formats_sql = format!(
        "SELECT f.format AS value, count(DISTINCT e.book_id) AS count
         FROM available_book_files f
         JOIN editions e ON e.id = f.edition_id
         WHERE 1=1 {scope}
         GROUP BY f.format
         ORDER BY count DESC, value ASC",
        scope = scope.replace("{column}", "e.book_id")
    );
    let formats: Vec<FacetValue> = sqlx::query_as(sqlx::AssertSqlSafe(formats_sql))
        .bind(mine)
        .bind(mine)
        .fetch_all(pool)
        .await?;

    let kinds_sql = format!(
        "SELECT b.publication_kind AS value, count(*) AS count
         FROM books b WHERE EXISTS (
             SELECT 1 FROM available_book_files f JOIN editions e ON e.id = f.edition_id
             WHERE e.book_id = b.id
         ) {scope}
         GROUP BY b.publication_kind ORDER BY value",
        scope = scope.replace("{column}", "b.id")
    );
    let publication_kinds: Vec<FacetValue> = sqlx::query_as(sqlx::AssertSqlSafe(kinds_sql))
        .bind(mine)
        .bind(mine)
        .fetch_all(pool)
        .await?;

    let languages_sql = format!(
        "SELECT b.language AS value, count(*) AS count
         FROM books b
         WHERE b.language IS NOT NULL AND b.language != ''
           AND EXISTS (
               SELECT 1 FROM available_book_files f
               JOIN editions e ON e.id = f.edition_id
               WHERE e.book_id = b.id
           )
           {scope}
         GROUP BY b.language
         ORDER BY count DESC, value ASC",
        scope = scope.replace("{column}", "b.id")
    );
    let languages: Vec<FacetValue> = sqlx::query_as(sqlx::AssertSqlSafe(languages_sql))
        .bind(mine)
        .bind(mine)
        .fetch_all(pool)
        .await?;

    let series_sql = format!(
        "SELECT CASE WHEN b.series_id IS NOT NULL THEN s.name
                     WHEN b.series_link_locked = 1 THEN NULL ELSE b.series END AS value,
                count(*) AS count
         FROM books b
         LEFT JOIN series s ON s.id = b.series_id
         WHERE EXISTS (
               SELECT 1 FROM available_book_files f
               JOIN editions e ON e.id = f.edition_id
               WHERE e.book_id = b.id
           )
           {scope}
         GROUP BY value
         HAVING value IS NOT NULL AND value != ''
         ORDER BY count DESC, value ASC
         LIMIT 200",
        scope = scope.replace("{column}", "b.id")
    );
    let series: Vec<FacetValue> = sqlx::query_as(sqlx::AssertSqlSafe(series_sql))
        .bind(mine)
        .bind(mine)
        .fetch_all(pool)
        .await?;

    let subjects_sql = format!(
        "SELECT COALESCE(MIN(CASE WHEN s.normalized_name=topic.concept THEN s.name END),MIN(s.name)), topic.concept, count(DISTINCT bs.book_id) AS count, json_group_array(DISTINCT s.normalized_name)
         FROM book_subjects bs
         JOIN subjects s ON s.id = bs.subject_id
         JOIN subject_concepts topic ON topic.normalized_name=s.normalized_name
         WHERE EXISTS (
             SELECT 1 FROM available_book_files f
             JOIN editions e ON e.id = f.edition_id
             WHERE e.book_id = bs.book_id
         )
         {scope}
         GROUP BY topic.concept
         ORDER BY count DESC, 1 ASC
         LIMIT 300",
        scope = scope.replace("{column}", "bs.book_id")
    );
    let subject_rows: Vec<(String, String, i64, String)> =
        sqlx::query_as(sqlx::AssertSqlSafe(subjects_sql))
            .bind(mine)
            .bind(mine)
            .fetch_all(pool)
            .await?;
    let subjects_facets: Vec<SubjectFacet> = subject_rows
        .into_iter()
        .filter(|(_, normalized, _, _)| subjects::is_displayable(normalized))
        .take(60)
        .map(|(name, normalized, count, aliases)| SubjectFacet {
            aliases: serde_json::from_str(&aliases).unwrap_or_default(),
            name,
            normalized,
            count,
        })
        .collect();

    Ok(BookFacets {
        formats,
        publication_kinds,
        languages,
        series,
        subjects: subjects_facets,
    })
}

pub async fn search_books(
    pool: &SqlitePool,
    query: &str,
    limit: i64,
    filters: &BookFilters,
) -> Result<Vec<BookSummary>, AppError> {
    search_rows(pool, query, filters, limit.clamp(1, 100), 0).await
}

pub async fn search_books_page(
    pool: &SqlitePool,
    query: &str,
    page: i64,
    page_size: i64,
    filters: &BookFilters,
) -> Result<BookPage, AppError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let offset = (page - 1).saturating_mul(page_size);
    let items = search_rows(pool, query, filters, page_size, offset).await?;
    let total = if (items.len() as i64) < page_size && (page == 1 || !items.is_empty()) {
        offset + items.len() as i64
    } else if fts_query(query).is_empty() {
        0
    } else {
        // Count the same visible IDs without constructing summaries or ranking again.
        let mut count = QueryBuilder::<Sqlite>::new(
            "SELECT count(*) FROM books b WHERE b.id IN (
              SELECT rowid FROM books_fts WHERE books_fts MATCH ",
        );
        count.push_bind(fts_query(query));
        include_series(&mut count, query, filters);
        count.build_query_scalar().fetch_one(pool).await?
    };
    Ok(BookPage {
        items,
        total,
        letters: Vec::new(),
        page,
        page_size,
    })
}

// Series matches and every visibility/filter predicate must be identical in
// the count, the paged results and the compact array used by other clients.
fn include_series(builder: &mut QueryBuilder<Sqlite>, query: &str, filters: &BookFilters) {
    builder
        .push(
            " UNION ALL
          SELECT bb.id FROM books bb
          WHERE bb.series_id IN (
              SELECT s.id FROM series s WHERE instr(lower(s.name), lower(",
        )
        .push_bind(query.trim().to_string())
        .push(")) > 0))");
    filters.push_predicates(builder, false, " AND ");
}

async fn search_rows(
    pool: &SqlitePool,
    query: &str,
    filters: &BookFilters,
    limit: i64,
    offset: i64,
) -> Result<Vec<BookSummary>, AppError> {
    let fts = fts_query(query);
    if fts.is_empty() {
        return Ok(Vec::new());
    }

    // Rank each FTS hit once, including for common prefixes. IN also
    // deduplicates books matching both the series and the title.
    let mut query_builder = QueryBuilder::<Sqlite>::new(
        "WITH hits AS MATERIALIZED (
             SELECT rowid AS book_id, bm25(books_fts) AS score
             FROM books_fts WHERE books_fts MATCH ",
    );
    query_builder
        .push_bind(fts)
        .push(") ")
        .push(BOOK_SELECT)
        .push(
            " LEFT JOIN hits h ON h.book_id = b.id
               WHERE b.id IN (SELECT book_id FROM hits",
        );
    include_series(&mut query_builder, query, filters);
    let normalized = bokhylle_core::identity::normalize_text(query);
    query_builder.push(" ORDER BY CASE WHEN b.normalized_title = ").push_bind(normalized.clone())
        .push(" THEN 0 WHEN EXISTS (SELECT 1 FROM book_authors ba JOIN authors a ON a.id = ba.author_id WHERE ba.book_id = b.id AND a.normalized_name = ")
        .push_bind(normalized.clone()).push(" ) THEN 1 WHEN instr(b.normalized_title, ").push_bind(normalized)
        .push(") = 1 THEN 2 ELSE 3 END, COALESCE(h.score, 0), b.created_at DESC, b.id DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);
    let rows: Vec<BookRow> = query_builder.build_query_as().fetch_all(pool).await?;
    Ok(rows.into_iter().map(BookRow::into_summary).collect())
}

pub async fn recent_books_visible(
    pool: &SqlitePool,
    limit: i64,
    mine: Option<i64>,
    viewer_id: i64,
) -> Result<Vec<BookSummary>, AppError> {
    // Personal recency means when *you* added it to your shelf, not when the
    // household acquired the file.
    let visibility = sharing::predicate("b.id", viewer_id);
    let sql = match mine {
        Some(_) => format!(
            "{BOOK_SELECT}
             JOIN user_books ub ON ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1
             {OWNED_FILTER} AND {visibility}
             ORDER BY ub.added_at DESC, b.id DESC LIMIT ?"
        ),
        None => {
            format!(
                "{BOOK_SELECT} {OWNED_FILTER} AND {visibility} ORDER BY b.created_at DESC, b.id DESC LIMIT ?"
            )
        }
    };
    let mut query = sqlx::query_as::<_, BookRow>(sqlx::AssertSqlSafe(sql));
    if let Some(mine) = mine {
        query = query.bind(mine);
    }
    let rows = query.bind(limit.clamp(1, 50)).fetch_all(pool).await?;
    Ok(rows.into_iter().map(BookRow::into_summary).collect())
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadingProgress {
    pub book: BookSummary,
    pub percentage: f64,
    pub updated_at: i64,
    pub source: String,
    pub browser_file_id: Option<i64>,
    pub browser_percentage: Option<f64>,
    /// The latest readable locator's own file, when it can be identified.
    pub resume_file_id: Option<i64>,
    pub epub_file_id: Option<i64>,
}

/// One unfinished entry per book, from the most recent reader activity.
/// Browser and KOReader locators remain independent.
pub async fn continue_reading(
    pool: &SqlitePool,
    user_id: i64,
    limit: i64,
    shelf_only: bool,
) -> Result<Vec<ReadingProgress>, AppError> {
    let shelf = if shelf_only {
        "AND EXISTS (
             SELECT 1 FROM user_books ub
             WHERE ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1
         )"
    } else {
        ""
    };
    let select = BOOK_SELECT.replace(
        "FROM books b",
        ", latest.percentage, latest.updated_at,
       latest.source, latest.resume_file_id, browser_last.book_file_id AS browser_file_id,
       browser_last.percentage AS browser_percentage,
       (SELECT f.id FROM available_book_files f JOIN editions e ON e.id = f.edition_id
        WHERE e.book_id = b.id AND f.format = 'epub' ORDER BY f.id LIMIT 1) AS epub_file_id
       FROM books b",
    );
    let visibility = sharing::predicate("b.id", user_id);
    let sql = format!(
        "WITH browser AS (
             SELECT e.book_id, p.book_file_id, p.percentage, p.updated_at,
                    ROW_NUMBER() OVER (
                        PARTITION BY e.book_id ORDER BY p.updated_at DESC, p.revision DESC
                    ) AS rank
             FROM browser_reading_positions p
             JOIN available_book_files f ON f.id = p.book_file_id AND f.sha256 = p.sha256
             JOIN editions e ON e.id = f.edition_id
             WHERE p.user_id = ? AND p.completed = 0
               AND p.percentage > 0 AND p.percentage < 0.995
         ), activity AS (
             SELECT rp.book_id, rp.percentage, rp.updated_at, rp.source,
                    CASE WHEN (f.format = 'epub' AND rp.locator GLOB '/body/DocFragment*')
                           OR (f.format IN ('pdf','cbz') AND rp.locator GLOB '[1-9]*'
                               AND rp.locator NOT GLOB '*[^0-9]*')
                         THEN f.id END AS resume_file_id
             FROM reading_progress rp
             LEFT JOIN available_book_files f ON f.id = rp.book_file_id
               AND f.edition_id IN (SELECT id FROM editions WHERE book_id = rp.book_id)
             WHERE rp.user_id = ? AND rp.book_id IS NOT NULL
               AND rp.source != 'bokhylle'
               AND rp.percentage > 0 AND rp.percentage < 0.995
             UNION ALL
             SELECT book_id, percentage, updated_at, 'bokhylle' AS source, book_file_id
             FROM browser WHERE rank = 1
         ), latest AS (
             SELECT book_id, percentage, updated_at, source, resume_file_id,
                    ROW_NUMBER() OVER (
                        PARTITION BY book_id ORDER BY updated_at DESC,
                        CASE source WHEN 'koreader' THEN 0 ELSE 1 END, resume_file_id DESC
                    ) AS rank
             FROM activity
         )
         {select}
         JOIN latest ON latest.book_id = b.id AND latest.rank = 1
         LEFT JOIN browser browser_last
           ON browser_last.book_id = b.id AND browser_last.rank = 1
         {OWNED_FILTER} AND {visibility}
         {shelf}
         AND NOT EXISTS (
             SELECT 1 FROM user_book_completions c
             WHERE c.user_id = ? AND c.book_id = b.id
         )
         ORDER BY latest.updated_at DESC, b.id DESC LIMIT ?"
    );
    let mut query = sqlx::query_as::<_, ProgressRow>(sqlx::AssertSqlSafe(sql));
    query = query.bind(user_id).bind(user_id);
    if shelf_only {
        query = query.bind(user_id);
    }
    query = query.bind(user_id);
    let rows = query.bind(limit.clamp(1, 50)).fetch_all(pool).await?;
    Ok(rows.into_iter().map(ProgressRow::into_progress).collect())
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissingFile {
    pub book_id: i64,
    pub title: String,
    pub path: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LibraryHealth {
    pub books: i64,
    pub files: i64,
    pub missing_covers: i64,
    pub missing_descriptions: i64,
    pub missing_languages: i64,
    pub missing_files: i64,
    pub missing_file_samples: Vec<MissingFile>,
    pub file_issues: Vec<super::reconcile::FileIssue>,
}

#[derive(FromRow)]
struct HealthCounts {
    books: i64,
    files: i64,
    missing_covers: i64,
    missing_descriptions: i64,
    missing_languages: i64,
}

/// Actionable gaps rather than a score: what an admin could fix.
pub async fn library_health(pool: &SqlitePool) -> Result<LibraryHealth, AppError> {
    let counts: HealthCounts = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) AS books,
                (SELECT count(*) FROM available_book_files) AS files,
                coalesce(sum(CASE WHEN has_cover = 0 THEN 1 ELSE 0 END), 0) AS missing_covers,
                coalesce(sum(CASE WHEN has_description = 0 THEN 1 ELSE 0 END), 0) AS missing_descriptions,
                coalesce(sum(CASE WHEN language IS NULL OR trim(language) = '' THEN 1 ELSE 0 END), 0) AS missing_languages
         FROM ({BOOK_SELECT} {OWNED_FILTER})"
    )))
    .fetch_one(pool)
    .await?;

    let files: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT b.id, b.title, f.path
         FROM available_book_files f
         JOIN editions e ON e.id = f.edition_id
         JOIN books b ON b.id = e.book_id
         ORDER BY b.normalized_title COLLATE NOCASE, f.id",
    )
    .fetch_all(pool)
    .await?;
    let missing = tokio::task::spawn_blocking(move || {
        files
            .into_iter()
            .filter(|(_, _, path)| !std::path::Path::new(path).exists())
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|error| AppError::Unavailable(error.to_string()))?;
    let samples = missing
        .iter()
        .take(10)
        .map(|(book_id, title, path)| MissingFile {
            book_id: *book_id,
            title: title.clone(),
            path: path.clone(),
        })
        .collect();
    let file_issues = sqlx::query_as("SELECT f.id AS file_id, e.book_id, b.title, f.path,
        f.replacement_sha256, f.replacement_title, f.delete_scope FROM book_files f
        JOIN editions e ON e.id = f.edition_id JOIN books b ON b.id = e.book_id
        WHERE f.replacement_sha256 IS NOT NULL OR f.delete_scope IS NOT NULL ORDER BY f.id LIMIT 100")
        .fetch_all(pool).await?;
    Ok(LibraryHealth {
        file_issues,
        books: counts.books,
        files: counts.files,
        missing_covers: counts.missing_covers,
        missing_descriptions: counts.missing_descriptions,
        missing_languages: counts.missing_languages,
        missing_files: missing.len() as i64,
        missing_file_samples: samples,
    })
}

/// Deterministic, seeded sampling: the same user and day produce the same
/// highlights, and a changed day reshuffles modestly. Never `RANDOM()`, so
/// Home does not look arbitrary between refreshes.
pub async fn highlight_books_visible(
    pool: &SqlitePool,
    limit: i64,
    mine: Option<i64>,
    seed: i64,
    viewer_id: i64,
) -> Result<Vec<BookSummary>, AppError> {
    let visibility = sharing::predicate("b.id", viewer_id);
    let exclusions = relevance::EXCLUSIONS;
    let language_filter = relevance::LANGUAGE_FILTER;
    let preferred = serde_json::to_string(&relevance::preferred_languages(pool, viewer_id).await?)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let shelf = if mine.is_some() {
        "AND EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1)"
    } else {
        ""
    };
    let sql = format!("WITH viewer(id) AS (SELECT ?), preferred(language) AS (SELECT lower(value) FROM json_each(?)), {TOPIC_MAP}
        SELECT b.id FROM books b WHERE EXISTS (SELECT 1 FROM editions e JOIN available_book_files f ON f.edition_id = e.id WHERE e.book_id = b.id)
        AND {visibility} {exclusions} {language_filter} {shelf}");
    let mut query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql))
        .bind(viewer_id)
        .bind(preferred);
    if let Some(mine) = mine {
        query = query.bind(mine);
    }
    let mut ids = query.fetch_all(pool).await?;
    ids.sort_by_cached_key(|id| rediscovery_order(seed as u64, *id));
    ids.truncate(limit.clamp(1, 50) as usize);
    let books = books_by_ids(pool, &ids, viewer_id).await?;
    let mut by_id: std::collections::HashMap<_, _> = books.into_iter().map(|b| (b.id, b)).collect();
    Ok(ids.into_iter().filter_map(|id| by_id.remove(&id)).collect())
}

fn rediscovery_order(seed: u64, id: i64) -> u64 {
    // SplitMix64's avalanche mixes the day into every book's order instead of
    // adding a constant to fixed book-id residues.
    let mut value = seed ^ (id as u64).wrapping_mul(0x9e3779b97f4a7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

pub async fn get_book(pool: &SqlitePool, id: i64) -> Result<Option<BookDetail>, AppError> {
    let sql = format!("{BOOK_SELECT} WHERE b.id = ?");
    let row: Option<BookRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    let (description, reading_direction, legacy_series_text, sharing_managed): (
        Option<String>,
        Option<String>,
        Option<String>,
        bool,
    ) = sqlx::query_as(
        "SELECT description, reading_direction, series, sharing_managed FROM books WHERE id = ?",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;

    let edition_rows: Vec<EditionRow> = sqlx::query_as(
        "SELECT id, title, language, publication_year, isbn10, isbn13, publisher, is_unknown,
                provider, provider_key
             FROM editions WHERE book_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let file_rows: Vec<(i64, i64, String, i64, String)> = sqlx::query_as(
        "SELECT f.id, f.edition_id, f.format, f.size, f.path
         FROM available_book_files f
         JOIN editions e ON e.id = f.edition_id
         WHERE e.book_id = ? ORDER BY f.id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let files: Vec<FileDetail> = file_rows
        .into_iter()
        .map(|(id, edition_id, format, size, path)| FileDetail {
            id,
            edition_id,
            format,
            size,
            filename: std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or(path),
        })
        .collect();

    let mut editions = Vec::new();
    for row in edition_rows {
        let metadata_sources = metadata_fields::sources(pool, Scope::Edition(row.id)).await?;
        let manual_year = metadata_sources
            .iter()
            .any(|source| source.field == "publicationYear" && source.manual);
        let manual_language = metadata_sources
            .iter()
            .any(|source| source.field == "language" && source.manual);
        // A catalogue work is not a verified edition; explicit corrections
        // are still meaningful when there is no local file.
        let unverified_work = row.provider.as_deref() == Some("openlibrary")
            && row
                .provider_key
                .as_deref()
                .is_some_and(|key| key.starts_with("/works/"))
            && !files.iter().any(|file| file.edition_id == row.id);
        editions.push(EditionDetail {
            id: row.id,
            title: row.title,
            language: (!unverified_work || manual_language)
                .then_some(row.language)
                .flatten(),
            publication_year: (!unverified_work || manual_year)
                .then_some(row.publication_year)
                .flatten(),
            isbn10: (!unverified_work).then_some(row.isbn10).flatten(),
            isbn13: (!unverified_work).then_some(row.isbn13).flatten(),
            publisher: row.publisher,
            unknown: unverified_work || row.is_unknown != 0,
            metadata_sources,
        });
    }

    let available_languages: Vec<String> = sqlx::query_scalar(
        "SELECT language FROM book_available_languages WHERE book_id = ? ORDER BY language",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let publication_year = editions
        .iter()
        .filter_map(|edition| edition.publication_year)
        .min();

    let subject_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.name, s.normalized_name
         FROM book_subjects bs
         JOIN subjects s ON s.id = bs.subject_id
         WHERE bs.book_id = ?
         ORDER BY bs.position, s.name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let subjects_list: Vec<SubjectName> = subject_rows
        .into_iter()
        .filter(|(_, normalized)| subjects::is_displayable(normalized))
        .map(|(name, normalized)| SubjectName { name, normalized })
        .collect();

    let author_refs: Vec<AuthorRef> = sqlx::query_as::<_, (i64, String)>(
        "SELECT a.id, a.name
         FROM book_authors ba
         JOIN authors a ON a.id = ba.author_id
         WHERE ba.book_id = ?
         ORDER BY ba.position, a.name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, name)| AuthorRef { id, name })
    .collect();

    let summary = row.into_summary();

    let metadata_sources = metadata_fields::sources(pool, Scope::Book(id)).await?;
    let manual_language = metadata_sources
        .iter()
        .any(|source| source.field == "language" && source.manual);
    let language = if manual_language {
        summary.language.clone()
    } else if let Some(file) = files.first() {
        editions
            .iter()
            .find(|edition| edition.id == file.edition_id)
            .and_then(|edition| edition.language.clone())
    } else if editions.iter().all(|edition| edition.unknown) && !available_languages.is_empty() {
        None
    } else {
        summary.language
    };

    Ok(Some(BookDetail {
        metadata_sources,
        id: summary.id,
        title: summary.title,
        authors: summary.authors,
        author_refs,
        language,
        available_languages,
        series: summary.series,
        legacy_series_text,
        series_number: summary.series_number,
        series_id: summary.series_id,
        series_sort_order: summary.series_sort_order,
        publication_kind: summary.publication_kind,
        reading_direction,
        has_cover: summary.has_cover,
        added_at: summary.added_at,
        rating: summary.rating,
        rating_count: summary.rating_count,
        rating_source: summary.rating_source,
        description,
        publication_year,
        sharing: None,
        sharing_managed,
        shared_in_household: true,
        on_shelf: false,
        preference: None,
        browser_file_id: None,
        subjects: subjects_list,
        editions,
        files,
    }))
}

/// The canonical existing-file choice, shared by any surface that needs to
/// pick among a book's files. The order matches the release evaluator: format
/// preference first (EPUB before the PDF fallback, unless a format is
/// preferred), then the preferred language order, then file id.
/// Like `preferred_existing_file`, but when languages are configured it only
/// returns a file whose edition language is explicitly allowed. Automation
/// uses this so a wrong-language local copy is never silently sent.
pub async fn existing_file_in_languages(
    pool: &SqlitePool,
    book_id: i64,
    preferred_format: Option<&str>,
    preferred_languages: &[String],
) -> Result<Option<i64>, AppError> {
    if preferred_languages.is_empty() {
        return preferred_existing_file(pool, book_id, preferred_format, preferred_languages).await;
    }
    let language_list = format!(",{},", preferred_languages.join(","));
    let format = preferred_format.unwrap_or("any").to_ascii_lowercase();
    Ok(sqlx::query_scalar(
        "SELECT f.id
         FROM available_book_files f
         JOIN editions e ON e.id = f.edition_id
         WHERE e.book_id = ?
           AND instr(?, ',' || COALESCE(e.language, '') || ',') > 0
         ORDER BY
           CASE
             WHEN ? IN ('epub', 'pdf') THEN CASE WHEN f.format = ? THEN 0 ELSE 1 END
             ELSE CASE f.format WHEN 'epub' THEN 0 ELSE 1 END
           END,
           instr(?, ',' || COALESCE(e.language, '') || ','),
           f.id
         LIMIT 1",
    )
    .bind(book_id)
    .bind(&language_list)
    .bind(&format)
    .bind(&format)
    .bind(&language_list)
    .fetch_optional(pool)
    .await?)
}

pub async fn preferred_existing_file(
    pool: &SqlitePool,
    book_id: i64,
    preferred_format: Option<&str>,
    preferred_languages: &[String],
) -> Result<Option<i64>, AppError> {
    let language_list = if preferred_languages.is_empty() {
        String::new()
    } else {
        format!(",{},", preferred_languages.join(","))
    };
    let format = preferred_format.unwrap_or("any").to_ascii_lowercase();

    Ok(sqlx::query_scalar(
        "SELECT f.id
         FROM available_book_files f
         JOIN editions e ON e.id = f.edition_id
         WHERE e.book_id = ?
         ORDER BY
           CASE
             WHEN ? IN ('epub', 'pdf') THEN CASE WHEN f.format = ? THEN 0 ELSE 1 END
             ELSE CASE f.format WHEN 'epub' THEN 0 ELSE 1 END
           END,
           CASE
             WHEN ? <> '' AND instr(?, ',' || COALESCE(e.language, '') || ',') > 0
             THEN instr(?, ',' || COALESCE(e.language, '') || ',')
             ELSE 999
           END,
           f.id
         LIMIT 1",
    )
    .bind(book_id)
    .bind(&format)
    .bind(&format)
    .bind(&language_list)
    .bind(&language_list)
    .bind(&language_list)
    .fetch_optional(pool)
    .await?)
}

/// Which letters actually have results under the current sort and filters,
/// ignoring the active letter itself so the index never disables the
/// current selection.
pub async fn book_letters(
    pool: &SqlitePool,
    sort: &str,
    filters: &BookFilters,
) -> Result<Vec<String>, AppError> {
    let author_sort = sort == "author";
    let mut filters = filters.clone();
    filters.letter = None;
    let mut query = if author_sort {
        QueryBuilder::<Sqlite>::new(
            "SELECT DISTINCT substr(a2.normalized_name, 1, 1) AS letter
             FROM books b
             JOIN book_authors ba2 ON ba2.book_id = b.id
             JOIN authors a2 ON a2.id = ba2.author_id",
        )
    } else {
        QueryBuilder::<Sqlite>::new(
            "SELECT DISTINCT substr(b.normalized_title, 1, 1) AS letter FROM books b",
        )
    };
    filters.push_predicates(&mut query, author_sort, " WHERE ");
    query.push(" ORDER BY letter");
    let letters: Vec<String> = query.build_query_scalar().fetch_all(pool).await?;
    Ok(letters
        .into_iter()
        .filter(|letter| !letter.is_empty())
        .map(|letter| letter.to_lowercase())
        .collect())
}

pub async fn list_authors(
    pool: &SqlitePool,
    mine: Option<i64>,
    following_only: bool,
    user_id: i64,
) -> Result<Vec<AuthorSummary>, AppError> {
    list_authors_limited(pool, mine, following_only, user_id, None).await
}

pub async fn list_authors_limited(
    pool: &SqlitePool,
    mine: Option<i64>,
    following_only: bool,
    user_id: i64,
    limit: Option<i64>,
) -> Result<Vec<AuthorSummary>, AppError> {
    let visibility = sharing::predicate("ba.book_id", user_id);
    let rows: Vec<(i64, String, i64, i64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT a.id, a.name,
                (SELECT count(*) FROM author_follows af
                 WHERE af.author_id = a.id AND af.user_id = ?) AS following,
                COALESCE((SELECT af.auto_acquire FROM author_follows af
                 WHERE af.author_id = a.id AND af.user_id = ?), 0) AS auto_acquire,
                count(DISTINCT CASE WHEN EXISTS (
                    SELECT 1 FROM available_book_files f
                    JOIN editions e ON e.id = f.edition_id
                    WHERE e.book_id = ba.book_id
                ) AND (
                    ? IS NULL OR EXISTS (
                        SELECT 1 FROM user_books ub
                        WHERE ub.book_id = ba.book_id AND ub.user_id = ? AND ub.on_shelf = 1
                    )
                ) AND {visibility} THEN ba.book_id END) AS book_count
         FROM authors a
         LEFT JOIN book_authors ba ON ba.author_id = a.id
         WHERE ? = 0 OR EXISTS (
             SELECT 1 FROM author_follows af
             WHERE af.author_id = a.id AND af.user_id = ?
         )
         GROUP BY a.id
         HAVING following > 0 OR book_count > 0
         ORDER BY a.name COLLATE NOCASE, a.id LIMIT ?"
    )))
    .bind(user_id)
    .bind(user_id)
    .bind(mine)
    .bind(mine)
    .bind(if following_only { 1 } else { 0 })
    .bind(user_id)
    .bind(limit.map(|value| value.clamp(1, 100)).unwrap_or(-1))
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(id, name, following, auto_acquire, book_count)| AuthorSummary {
                id,
                name,
                book_count,
                following: following > 0,
                auto_acquire: auto_acquire > 0,
            },
        )
        .collect())
}

pub async fn get_author_visible(
    pool: &SqlitePool,
    id: i64,
    mine: Option<i64>,
    viewer_id: i64,
) -> Result<Option<AuthorDetail>, AppError> {
    let author_visibility = sharing::author_predicate("authors.id", viewer_id);
    let author: Option<(i64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, name FROM authors WHERE id = ? AND {author_visibility}"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let Some((id, name)) = author else {
        return Ok(None);
    };

    let visibility = sharing::predicate("b.id", viewer_id);
    let sql = format!(
        "{BOOK_SELECT}
         JOIN book_authors ba ON ba.book_id = b.id
         WHERE ba.author_id = ? AND {visibility}
           AND EXISTS (
               SELECT 1 FROM available_book_files f
               JOIN editions e ON e.id = f.edition_id
               WHERE e.book_id = b.id
           )
           AND (
               ? IS NULL OR EXISTS (
                   SELECT 1 FROM user_books ub
                   WHERE ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1
               )
           )
         ORDER BY b.normalized_title ASC, b.id ASC"
    );
    let rows: Vec<BookRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(mine)
        .bind(mine)
        .fetch_all(pool)
        .await?;

    Ok(Some(AuthorDetail {
        id,
        name,
        books: rows.into_iter().map(BookRow::into_summary).collect(),
    }))
}

pub struct DownloadTarget {
    pub title: String,
    pub authors: Vec<String>,
    pub format: String,
}

pub async fn get_download_target(
    pool: &SqlitePool,
    book_id: i64,
    file_id: i64,
) -> Result<Option<DownloadTarget>, AppError> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT b.title, COALESCE((
             SELECT group_concat(a.name, ', ')
             FROM book_authors ba JOIN authors a ON a.id = ba.author_id WHERE ba.book_id = b.id
         ), ''), f.format
         FROM available_book_files f
         JOIN editions e ON e.id = f.edition_id
         JOIN books b ON b.id = e.book_id
         WHERE f.id = ? AND b.id = ?",
    )
    .bind(file_id)
    .bind(book_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(title, authors, format)| DownloadTarget {
        title,
        authors: split_authors(&authors),
        format,
    }))
}

pub struct CoverTarget {
    pub isbn: Option<String>,
    pub cover_path: Option<String>,
    pub title: String,
    pub authors: Vec<String>,
}

pub async fn get_cover_target(
    pool: &SqlitePool,
    book_id: i64,
) -> Result<Option<CoverTarget>, AppError> {
    type CoverRow = (
        Option<String>,
        String,
        String,
        Option<String>,
        Option<String>,
    );

    let row: Option<CoverRow> = sqlx::query_as(
            "SELECT b.cover_path, b.title, COALESCE((
                 SELECT group_concat(a.name, ', ')
                 FROM book_authors ba JOIN authors a ON a.id = ba.author_id WHERE ba.book_id = b.id
             ), ''), (
                 SELECT e.isbn13 FROM editions e WHERE e.book_id = b.id AND e.isbn13 IS NOT NULL LIMIT 1
             ), (
                 SELECT e.isbn10 FROM editions e WHERE e.book_id = b.id AND e.isbn10 IS NOT NULL LIMIT 1
             )
             FROM books b WHERE b.id = ?",
        )
        .bind(book_id)
        .fetch_optional(pool)
        .await?;

    Ok(
        row.map(|(cover_path, title, authors, isbn13, isbn10)| CoverTarget {
            cover_path,
            title,
            authors: split_authors(&authors),
            isbn: isbn13.or(isbn10),
        }),
    )
}

pub fn fts_query(input: &str) -> String {
    fts_query_in(input, None)
}

/// Column-scoped FTS query: `Title` matches the title column only, `Author`
/// the author column only, `None` both. This keeps local result semantics in
/// step with the provider's type selection.
pub fn fts_query_in(input: &str, column: Option<&str>) -> String {
    let tokens: Vec<String> = input
        .split_whitespace()
        .map(|token| {
            token
                .chars()
                .filter(|character| character.is_alphanumeric())
                .collect::<String>()
        })
        .filter(|token| !token.is_empty())
        .map(|token| match column {
            Some(column) => format!("{column}:\"{token}\"*"),
            None => format!("\"{token}\"*"),
        })
        .collect();

    tokens.join(" ")
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SimilarBook {
    pub book: BookSummary,
    pub shared_subjects: Vec<String>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RelatedBooks {
    pub series: Vec<BookSummary>,
    pub author: Vec<BookSummary>,
    pub similar: Vec<SimilarBook>,
}

struct SimilarCandidate {
    score: i64,
    shared: Vec<(u8, String)>,
    language: Option<String>,
    year: Option<i64>,
}

#[derive(FromRow)]
struct RelatedSourceRow {
    language: Option<String>,
    series: Option<String>,
    series_id: Option<i64>,
    series_link_locked: i64,
}

pub async fn related_books_visible(
    pool: &SqlitePool,
    id: i64,
    viewer_id: i64,
) -> Result<RelatedBooks, AppError> {
    let visibility = sharing::predicate("b.id", viewer_id);
    let source: Option<RelatedSourceRow> = sqlx::query_as(
        "SELECT language, series, series_id, series_link_locked FROM books WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some(source) = source else {
        return Ok(RelatedBooks {
            series: Vec::new(),
            author: Vec::new(),
            similar: Vec::new(),
        });
    };

    let language = source.language;
    let series_id = source.series_id;
    let series = if source.series_link_locked == 1 && series_id.is_none() {
        None
    } else {
        source.series
    };
    let series_rail: Vec<BookSummary> = if series_id.is_some() || series.is_some() {
        let match_column = if series_id.is_some() {
            "b.series_id"
        } else {
            "b.series"
        };
        let legacy_filter = if series_id.is_some() {
            ""
        } else {
            "AND b.series_link_locked = 0"
        };
        let sql = format!(
            "{BOOK_SELECT}
             WHERE {match_column} = ? AND b.id != ?
               {legacy_filter}
               AND {visibility}
               AND EXISTS (
                   SELECT 1 FROM available_book_files f
                   JOIN editions e ON e.id = f.edition_id
                   WHERE e.book_id = b.id
               )
             ORDER BY b.series_sort_order IS NULL, b.series_sort_order,
                      b.normalized_title ASC
             LIMIT 12"
        );
        let mut query = sqlx::query_as::<_, BookRow>(sqlx::AssertSqlSafe(sql));
        query = if let Some(series_id) = series_id {
            query.bind(series_id)
        } else {
            query.bind(series.as_deref().unwrap_or_default().to_string())
        };
        let rows = query.bind(id).fetch_all(pool).await?;
        rows.into_iter().map(BookRow::into_summary).collect()
    } else {
        Vec::new()
    };
    let series_ids: Vec<i64> = series_rail.iter().map(|book| book.id).collect();

    let author_ids: Vec<i64> = sqlx::query_scalar(
        "SELECT author_id FROM book_authors WHERE book_id = ? ORDER BY position",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let mut author_rail: Vec<BookSummary> = Vec::new();
    if !author_ids.is_empty() {
        let author_placeholders = placeholders(author_ids.len());
        let sql = format!(
            "{BOOK_SELECT}
             WHERE b.id != ?
               AND EXISTS (
                   SELECT 1 FROM book_authors ba
                   WHERE ba.book_id = b.id AND ba.author_id IN ({author_placeholders})
               )
               AND {visibility}
               AND EXISTS (
                   SELECT 1 FROM available_book_files f
                   JOIN editions e ON e.id = f.edition_id
                   WHERE e.book_id = b.id
               )
             ORDER BY b.created_at DESC, b.id DESC
             LIMIT 24"
        );
        let mut query = sqlx::query_as::<_, BookRow>(sqlx::AssertSqlSafe(sql)).bind(id);
        for author_id in &author_ids {
            query = query.bind(author_id);
        }
        let rows = query.fetch_all(pool).await?;
        author_rail = rows
            .into_iter()
            .map(BookRow::into_summary)
            .filter(|book| !series_ids.contains(&book.id))
            .take(12)
            .collect();
    }

    let source_subjects: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT s.id, s.name, s.normalized_name
         FROM book_subjects bs
         JOIN subjects s ON s.id = bs.subject_id
         WHERE bs.book_id = ?
         ORDER BY bs.position",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let mut similar: Vec<SimilarBook> = Vec::new();
    if !source_subjects.is_empty() {
        let source_year: Option<i64> =
            sqlx::query_scalar("SELECT MIN(publication_year) FROM editions WHERE book_id = ?")
                .bind(id)
                .fetch_one(pool)
                .await?;

        let subject_ids: Vec<i64> = source_subjects
            .iter()
            .map(|(subject_id, _, _)| *subject_id)
            .collect();
        let subject_placeholders = placeholders(subject_ids.len());
        let author_clause = if author_ids.is_empty() {
            String::new()
        } else {
            format!(
                "AND NOT EXISTS (
                     SELECT 1 FROM book_authors ba2
                     WHERE ba2.book_id = b.id
                       AND ba2.author_id IN ({})
                 )",
                placeholders(author_ids.len())
            )
        };

        let sql = format!(
            "SELECT bs.book_id, s.name, s.normalized_name, b.language, b.series,
                    (SELECT MIN(publication_year) FROM editions e WHERE e.book_id = bs.book_id) AS year
             FROM book_subjects bs
             JOIN subjects s ON s.id = bs.subject_id
             JOIN books b ON b.id = bs.book_id
             WHERE bs.subject_id IN ({subject_placeholders})
               AND bs.book_id != ?
               AND {visibility}
               AND EXISTS (
                   SELECT 1 FROM available_book_files f
                   JOIN editions e2 ON e2.id = f.edition_id
                   WHERE e2.book_id = b.id
               )
               {author_clause}"
        );
        let mut query = sqlx::query_as::<
            _,
            (
                i64,
                String,
                String,
                Option<String>,
                Option<String>,
                Option<i64>,
            ),
        >(sqlx::AssertSqlSafe(sql));
        for subject_id in &subject_ids {
            query = query.bind(subject_id);
        }
        query = query.bind(id);
        for author_id in &author_ids {
            query = query.bind(author_id);
        }
        let rows = query.fetch_all(pool).await?;

        let mut candidates: HashMap<i64, SimilarCandidate> = HashMap::new();
        for (book_id, name, normalized, book_language, book_series, year) in rows {
            if book_series.is_some() && book_series == series {
                continue;
            }
            let Some(weight) = subjects::similarity_weight(&normalized) else {
                continue;
            };
            let candidate = candidates
                .entry(book_id)
                .or_insert_with(|| SimilarCandidate {
                    score: 0,
                    shared: Vec::new(),
                    language: book_language,
                    year,
                });
            if !candidate
                .shared
                .iter()
                .any(|(_, existing)| existing == &name)
            {
                candidate.score += weight as i64 * 2;
                candidate.shared.push((weight, name));
            }
        }

        for candidate in candidates.values_mut() {
            if candidate.language.is_some() && candidate.language == language {
                candidate.score += 1;
            }
            if let (Some(source_year), Some(year)) = (source_year, candidate.year)
                && (source_year - year).abs() <= 10
            {
                candidate.score += 1;
            }
        }

        let mut ranked: Vec<(i64, i64, Vec<String>)> = candidates
            .into_iter()
            .map(|(book_id, mut candidate)| {
                candidate
                    .shared
                    .sort_by_key(|left| std::cmp::Reverse(left.0));
                let shared = candidate
                    .shared
                    .into_iter()
                    .map(|(_, name)| name)
                    .take(3)
                    .collect();
                (book_id, candidate.score, shared)
            })
            .collect();
        ranked.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        ranked.truncate(8);

        let ids: Vec<i64> = ranked.iter().map(|(book_id, _, _)| *book_id).collect();
        let by_id: HashMap<i64, BookSummary> = books_by_ids(pool, &ids, viewer_id)
            .await?
            .into_iter()
            .map(|book| (book.id, book))
            .collect();
        similar = ranked
            .into_iter()
            .filter_map(|(book_id, _, shared_subjects)| {
                by_id.get(&book_id).cloned().map(|book| SimilarBook {
                    book,
                    shared_subjects,
                })
            })
            .collect();
    }

    Ok(RelatedBooks {
        series: series_rail,
        author: author_rail,
        similar,
    })
}

async fn books_by_ids(
    pool: &SqlitePool,
    ids: &[i64],
    viewer_id: i64,
) -> Result<Vec<BookSummary>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let visibility = sharing::predicate("b.id", viewer_id);
    let sql = format!(
        "{BOOK_SELECT} WHERE b.id IN ({}) AND {visibility}",
        placeholders(ids.len())
    );
    let mut query = sqlx::query_as::<_, BookRow>(sqlx::AssertSqlSafe(sql));
    for id in ids {
        query = query.bind(id);
    }
    let rows = query.fetch_all(pool).await?;
    let by_id: HashMap<i64, BookSummary> = rows
        .into_iter()
        .map(BookRow::into_summary)
        .map(|book| (book.id, book))
        .collect();
    Ok(ids.iter().filter_map(|id| by_id.get(id).cloned()).collect())
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(",")
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HomeRail {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub subject: Option<String>,
    pub books: Vec<BookSummary>,
}

/// Home rails: subjects ranked for the signed-in user. The household shelf
/// provides the candidate pool, but each user's own requests and deliveries
/// lift their interests, and hidden subjects are dropped for that user only.
pub async fn home_rails(pool: &SqlitePool, user_id: i64) -> Result<Vec<HomeRail>, AppError> {
    let taste = relevance::taste(pool, user_id).await?;
    let preferred_json =
        serde_json::to_string(&relevance::preferred_languages(pool, user_id).await?)
            .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let subject_json = serde_json::to_string(&taste.subjects)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let author_json = serde_json::to_string(&taste.authors)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let visibility = sharing::predicate("b.id", user_id);
    let personal = relevance::personal();
    let exclusions = relevance::EXCLUSIONS;
    let language_filter = relevance::LANGUAGE_FILTER;
    let taste_ctes = relevance::TASTE_CTES;
    let affinity = relevance::AFFINITY;
    let informative = subjects::informative_sql("topic.normalized_name");
    let request_visibility = sharing::predicate("a.book_id", user_id);
    let sql = format!("WITH viewer(id) AS (SELECT ?), preferred(language) AS (SELECT lower(value) FROM json_each(?)), {TOPIC_MAP},
        requests AS (
            SELECT topic.concept, count(DISTINCT a.book_id) AS count FROM acquisition_requests ar
            JOIN acquisitions a ON a.id = ar.acquisition_id JOIN book_subjects bs ON bs.book_id = a.book_id
            JOIN subjects request_subject ON request_subject.id=bs.subject_id
            JOIN topic_map topic ON topic.normalized_name=request_subject.normalized_name
            WHERE {request_visibility} AND ar.user_id = (SELECT id FROM viewer) AND NOT EXISTS (SELECT 1 FROM user_books rejected
                WHERE rejected.user_id = ar.user_id AND rejected.book_id = a.book_id AND rejected.preference = 'not_for_me')
            GROUP BY topic.concept
        )
        SELECT MIN(s.name), concept.concept, count(DISTINCT b.id), MAX(COALESCE(r.count, 0))
        FROM book_subjects bs JOIN subjects s ON s.id = bs.subject_id JOIN books b ON b.id = bs.book_id
        JOIN topic_map concept ON concept.normalized_name = s.normalized_name
        LEFT JOIN requests r ON r.concept = concept.concept
        WHERE EXISTS (SELECT 1 FROM editions e JOIN available_book_files f ON f.edition_id = e.id WHERE e.book_id = b.id)
          AND {visibility} {personal} {exclusions} {language_filter}
        GROUP BY concept.concept HAVING count(DISTINCT b.id) >= 3");
    let candidates: Vec<(String, String, i64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .bind(&preferred_json)
        .fetch_all(pool)
        .await?;
    let score = |normalized: &str| {
        taste
            .subjects
            .iter()
            .filter(|s| s.concept == subjects::concept(normalized))
            .map(|s| s.weight)
            .sum::<i64>()
            * subjects::similarity_weight(normalized).unwrap_or(0) as i64
    };
    let mut ranked: Vec<_> = candidates
        .into_iter()
        .filter(|(_, n, _, _)| score(n) > 0)
        .collect();
    let explicit = |normalized: &str| {
        taste
            .subjects
            .iter()
            .any(|s| s.concept == subjects::concept(normalized) && s.explicit)
    };
    ranked.sort_by(|a, b| {
        explicit(&b.1)
            .cmp(&explicit(&a.1))
            .then_with(|| score(&b.1).cmp(&score(&a.1)))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut rails = Vec::new();
    let liked_visibility = sharing::predicate("ub2.book_id", user_id);
    if let Some((_subject_name, normalized)) = sqlx::query_as::<_, (String, String)>(sqlx::AssertSqlSafe(format!(
        "WITH {TOPIC_MAP} SELECT MIN(topic.name), c.concept FROM user_books ub
         JOIN books b ON b.id=ub.book_id
         JOIN book_subjects bs ON bs.book_id=ub.book_id JOIN subjects topic ON topic.id=bs.subject_id
         JOIN topic_map c ON c.normalized_name=topic.normalized_name
         WHERE ub.user_id=? AND ub.preference='liked' AND {visibility} AND {informative}
           AND NOT EXISTS(SELECT 1 FROM user_subject_prefs hidden JOIN topic_map hc ON hc.normalized_name=hidden.normalized_name
             WHERE hidden.user_id=ub.user_id AND hidden.hidden=1 AND hc.concept=c.concept)
         GROUP BY c.concept ORDER BY count(DISTINCT ub.book_id) DESC, MIN(topic.name) LIMIT 1"
    )))
    .bind(user_id).fetch_optional(pool).await?
    {
        let sql = format!(
            "WITH viewer(id) AS (SELECT ?), preferred(language) AS (SELECT lower(value) FROM json_each(?)), {TOPIC_MAP} {taste_ctes} {BOOK_SELECT}
             WHERE EXISTS (
                   SELECT 1 FROM available_book_files f
                   JOIN editions e ON e.id = f.edition_id
                   WHERE e.book_id = b.id
               )
               AND NOT EXISTS (
                   SELECT 1 FROM user_books ub
                   WHERE ub.book_id = b.id AND ub.user_id = ?
                     AND ub.preference IN ('liked', 'not_for_me')
               )
               AND (
                   SELECT count(DISTINCT candidate.concept)
                   FROM book_subjects mine JOIN subjects topic ON topic.id = mine.subject_id
                   JOIN topic_map candidate ON candidate.normalized_name = topic.normalized_name
                   WHERE {informative} AND mine.book_id = b.id
                     AND candidate.concept IN (
                         SELECT c2.concept
                         FROM user_books ub2
                         JOIN book_subjects bs2 ON bs2.book_id = ub2.book_id
                         JOIN subjects s2 ON s2.id = bs2.subject_id
                         JOIN topic_map c2 ON c2.normalized_name = s2.normalized_name
                         WHERE ub2.user_id = ? AND ub2.preference = 'liked' AND {liked_visibility}
                     )
               ) >= 2
             AND {visibility} {personal} {exclusions} {language_filter}
             ORDER BY {affinity} DESC, b.created_at DESC, b.id DESC
             LIMIT 12"
        );
        let rows: Vec<BookRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(user_id)
            .bind(&preferred_json)
            .bind(&subject_json)
            .bind(&author_json)
            .bind(user_id)
            .bind(user_id)
            .fetch_all(pool)
            .await?;
        let books: Vec<BookSummary> = rows.into_iter().map(BookRow::into_summary).collect();
        if books.len() >= 3 {
            rails.push(HomeRail {
                key: format!("liked-{normalized}"),
                title: "Based on books you liked".to_string(),
                subtitle: None,
                subject: None,
                books,
            });
        }
    }

    let mut used = std::collections::HashSet::new();
    for (name, normalized, _, requested) in &ranked {
        if rails.len() >= 5 {
            break;
        }
        let concept = subjects::concept(normalized).to_string();
        if used.contains(&concept) {
            continue;
        }
        let books =
            books_for_subject(pool, user_id, normalized, 12, &taste, &preferred_json).await?;
        if books.len() < 3
            || rails.iter().any(|r: &HomeRail| {
                let common = books
                    .iter()
                    .filter(|b| r.books.iter().any(|other| other.id == b.id))
                    .count();
                common * 4 >= books.len().min(r.books.len()) * 3
            })
        {
            continue;
        }
        used.insert(concept);
        rails.push(HomeRail {
            key: format!(
                "{}-{normalized}",
                if *requested >= 2 { "for-you" } else { "shelf" }
            ),
            title: if *requested >= 2 {
                format!("Because you requested {name}")
            } else {
                name.clone()
            },
            subtitle: (*requested < 2).then(|| {
                if explicit(normalized) {
                    "Chosen in your reading interests"
                } else {
                    "Based on books you chose"
                }
                .to_string()
            }),
            subject: Some(normalized.clone()),
            books,
        });
    }
    Ok(rails)
}

pub async fn hidden_subjects(pool: &SqlitePool, user_id: i64) -> Result<Vec<String>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT c.concept FROM user_subject_prefs h JOIN subject_concepts c ON c.normalized_name = h.normalized_name
         WHERE h.user_id = ? AND h.hidden = 1 ORDER BY c.concept",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?)
}

pub async fn set_subject_hidden(
    pool: &SqlitePool,
    user_id: i64,
    normalized: &str,
    hidden: bool,
) -> Result<(), AppError> {
    let normalized = subjects::normalized(normalized);
    let normalized = subjects::concept(&normalized);
    if hidden {
        sqlx::query(
            "INSERT INTO user_subject_prefs (user_id, normalized_name, hidden)
             VALUES (?, ?, 1)
             ON CONFLICT(user_id, normalized_name)
             DO UPDATE SET hidden = 1, updated_at = unixepoch()",
        )
        .bind(user_id)
        .bind(normalized)
        .execute(pool)
        .await?;
    } else {
        sqlx::query("DELETE FROM user_subject_prefs WHERE user_id = ? AND normalized_name IN (SELECT normalized_name FROM subject_concepts WHERE concept = ?)")
            .bind(user_id)
            .bind(normalized)
            .execute(pool)
            .await?;
    }
    Ok(())
}

async fn books_for_subject(
    pool: &SqlitePool,
    user_id: i64,
    normalized: &str,
    limit: i64,
    taste: &relevance::Taste,
    preferred_json: &str,
) -> Result<Vec<BookSummary>, AppError> {
    let visibility = sharing::predicate("b.id", user_id);
    let personal = relevance::personal();
    let exclusions = relevance::EXCLUSIONS;
    let taste_ctes = relevance::TASTE_CTES;
    let affinity = relevance::AFFINITY;
    let language_filter = relevance::LANGUAGE_FILTER;
    let subject_json = serde_json::to_string(&taste.subjects)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let author_json = serde_json::to_string(&taste.authors)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let sql = format!(
        "WITH viewer(id) AS (SELECT ?), preferred(language) AS (SELECT lower(value) FROM json_each(?)), {TOPIC_MAP} {taste_ctes} {BOOK_SELECT}
         WHERE b.id IN (
             SELECT bs.book_id FROM book_subjects bs
             JOIN subjects s ON s.id = bs.subject_id
             JOIN topic_map concept ON concept.normalized_name = s.normalized_name
             WHERE concept.concept = ?
         )
           AND EXISTS (
               SELECT 1 FROM available_book_files f
               JOIN editions e ON e.id = f.edition_id
               WHERE e.book_id = b.id
           )
           AND {visibility} {personal} {exclusions} {language_filter}
         ORDER BY {affinity} DESC, b.created_at DESC, b.id DESC
         LIMIT ?"
    );
    let rows: Vec<BookRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .bind(preferred_json)
        .bind(subject_json)
        .bind(author_json)
        .bind(normalized)
        .bind(limit.clamp(1, 24))
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(BookRow::into_summary).collect())
}

/// A child's Home: only what is on their own shelf, no household browsing.
pub async fn shelf_rails(pool: &SqlitePool, user_id: i64) -> Result<Vec<HomeRail>, AppError> {
    let sql = format!(
        "{BOOK_SELECT}
         JOIN user_books ub ON ub.book_id = b.id AND ub.user_id = ? AND ub.on_shelf = 1
         WHERE EXISTS (
             SELECT 1 FROM available_book_files f
             JOIN editions e ON e.id = f.edition_id
             WHERE e.book_id = b.id
         )
         ORDER BY ub.added_at DESC, b.id DESC
         LIMIT 24"
    );
    let rows: Vec<BookRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_all(pool)
        .await?;
    let books: Vec<BookSummary> = rows.into_iter().map(BookRow::into_summary).collect();
    if books.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![HomeRail {
        key: "my-shelf".to_string(),
        title: "My shelf".to_string(),
        subtitle: None,
        subject: None,
        books,
    }])
}

// Viewer-free consumers can see only shared books.
pub async fn comic_shelf(
    pool: &SqlitePool,
    mine: Option<i64>,
    sort: &str,
    page: i64,
    page_size: i64,
) -> Result<ComicShelfPage, AppError> {
    comic_shelf_visible(pool, mine, mine.unwrap_or(-1), sort, page, page_size).await
}
pub async fn books_in_collection(pool: &SqlitePool, id: i64) -> Result<Vec<BookSummary>, AppError> {
    books_in_collection_visible(pool, id, -1).await
}
pub async fn book_facets(pool: &SqlitePool, mine: Option<i64>) -> Result<BookFacets, AppError> {
    book_facets_visible(pool, mine, mine.unwrap_or(-1)).await
}
pub async fn recent_books(
    pool: &SqlitePool,
    limit: i64,
    mine: Option<i64>,
) -> Result<Vec<BookSummary>, AppError> {
    recent_books_visible(pool, limit, mine, mine.unwrap_or(-1)).await
}
pub async fn highlight_books(
    pool: &SqlitePool,
    limit: i64,
    mine: Option<i64>,
    seed: i64,
) -> Result<Vec<BookSummary>, AppError> {
    highlight_books_visible(pool, limit, mine, seed, mine.unwrap_or(-1)).await
}
pub async fn get_author(
    pool: &SqlitePool,
    id: i64,
    mine: Option<i64>,
) -> Result<Option<AuthorDetail>, AppError> {
    get_author_visible(pool, id, mine, mine.unwrap_or(-1)).await
}
pub async fn related_books(pool: &SqlitePool, id: i64) -> Result<RelatedBooks, AppError> {
    related_books_visible(pool, id, -1).await
}
