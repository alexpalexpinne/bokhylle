use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;

use std::sync::Arc;

use bokhylle_acquisition::testing::{FakeDownloadProvider, FakeIndexerProvider};
use bokhylle_metadata::AuthorProfile;
use bokhylle_metadata::MetadataResult;
use bokhylle_metadata::testing::FakeMetadataProvider;
use bokhylle_server::auth::Role;

mod common;

async fn get(test_app: &common::TestApp, uri: &str, cookie: &str) -> axum::response::Response {
    test_app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri(uri)
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn get_json(test_app: &common::TestApp, uri: &str, cookie: &str) -> Value {
    let response = get(test_app, uri, cookie).await;
    assert_eq!(response.status(), StatusCode::OK, "uri: {uri}");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

async fn send(
    test_app: &common::TestApp,
    method: &str,
    uri: &str,
    cookie: &str,
    payload: Option<Value>,
) -> axum::response::Response {
    let mut builder = Request::builder().method(method).uri(uri);
    if !cookie.is_empty() {
        builder = builder.header(header::COOKIE, cookie);
    }
    let body = match payload {
        Some(payload) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&payload).unwrap())
        }
        None => Body::empty(),
    };
    test_app
        .router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap()
}

async fn wait_for_scan(test_app: &common::TestApp, cookie: &str) -> Value {
    for _ in 0..200 {
        let status = get_json(test_app, "/api/library/scan/status", cookie).await;
        if status["running"] == false
            && (status["summary"].is_object() || status["error"].is_string())
        {
            return status;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("scan did not finish in time");
}

async fn trigger_scan(test_app: &common::TestApp, cookie: &str) -> StatusCode {
    test_app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/scan")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn author_photos_resolve_and_cache() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 2).unwrap();

    let metadata = Arc::new(FakeMetadataProvider::new(vec![]));
    metadata.set_author("Andy Weir", "OL123A", vec![0xFFu8; 4096]);

    let test_app = common::test_app_full(
        library_dir.path().to_path_buf(),
        metadata,
        Arc::new(FakeIndexerProvider::default()),
        Arc::new(FakeDownloadProvider::default()),
    )
    .await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;
    assert_eq!(trigger_scan(&test_app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&test_app, &cookie).await;

    let authors = get_json(&test_app, "/api/authors?scope=household", &cookie).await;
    let andy = authors
        .as_array()
        .unwrap()
        .iter()
        .find(|author| author["name"] == "Andy Weir")
        .expect("Andy Weir indexed");
    let andy_id = andy["id"].as_i64().unwrap();

    let response = get(&test_app, &format!("/api/authors/{andy_id}/photo"), &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/jpeg"
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(body.len() >= 4096);

    // the resolved OLID is persisted for later requests
    let olid: Option<String> = sqlx::query_scalar("SELECT olid FROM authors WHERE id = ?")
        .bind(andy_id)
        .fetch_one(&test_app.state.db)
        .await
        .unwrap();
    assert_eq!(olid.as_deref(), Some("OL123A"));

    // an author the provider cannot resolve has no photo
    let other = authors
        .as_array()
        .unwrap()
        .iter()
        .find(|author| author["name"] != "Andy Weir")
        .expect("another author indexed");
    let other_id = other["id"].as_i64().unwrap();
    let response = get(
        &test_app,
        &format!("/api/authors/{other_id}/photo"),
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn transient_author_photos_use_the_provider_key_without_creating_an_author() {
    let metadata = Arc::new(FakeMetadataProvider::new(vec![]).named("openlibrary"));
    metadata.set_author("Example Author", "OL123A", vec![0xFFu8; 4096]);
    let app = common::test_app_with_metadata(metadata).await;
    app.state
        .auth
        .create_user("reader", "password123", Role::User)
        .await
        .unwrap();
    let cookie = common::login(&app, "reader", "password123").await;

    let response = get(
        &app,
        "/api/discover/authors/photo?providerKey=OL123A",
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/jpeg"
    );
    let response = get(
        &app,
        "/api/discover/authors/photo?providerKey=../../bad",
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM authors")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn transient_author_photo_misses_are_cached_but_errors_are_not() {
    let provider = Arc::new(FakeMetadataProvider::new(vec![]).named("openlibrary"));
    let app = common::test_app_with_metadata(provider.clone()).await;
    app.state
        .auth
        .create_user("reader", "password123", Role::User)
        .await
        .unwrap();
    let cookie = common::login(&app, "reader", "password123").await;

    for _ in 0..2 {
        let response = get(
            &app,
            "/api/discover/authors/photo?providerKey=OL456A",
            &cookie,
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(provider.calls(), 1);

    provider.set_failing(true);
    for _ in 0..2 {
        let response = get(
            &app,
            "/api/discover/authors/photo?providerKey=OL789A",
            &cookie,
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(provider.calls(), 3, "provider errors must remain retryable");
}

#[tokio::test]
async fn author_profiles_use_stable_ids_cache_results_and_block_children() {
    let provider = Arc::new(FakeMetadataProvider::new(vec![]).named("openlibrary"));
    provider.set_author_profile(
        "OL123A",
        AuthorProfile {
            bio: Some("A short biography.".to_string()),
            birth_date: Some("1900".to_string()),
            death_date: None,
        },
    );
    provider.set_author("Local Author", "OL456A", vec![]);
    provider.set_author_profile(
        "OL456A",
        AuthorProfile {
            bio: Some("A local author's biography.".to_string()),
            birth_date: None,
            death_date: None,
        },
    );
    let app = common::test_app_with_metadata(provider.clone()).await;
    app.state
        .auth
        .create_user("adult", "password123", Role::User)
        .await
        .unwrap();
    let child = app
        .state
        .auth
        .create_user("child", "password123", Role::User)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET profile_type = 'child' WHERE id = ?")
        .bind(child.id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let adult_cookie = common::login(&app, "adult", "password123").await;
    let child_cookie = common::login(&app, "child", "password123").await;
    let author_id: i64 = sqlx::query_scalar(
        "INSERT INTO authors (name, normalized_name) VALUES ('Example Author', 'example author') RETURNING id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    bokhylle_server::external_ids::link_author(&app.state.db, author_id, "openlibrary", "OL123A")
        .await
        .unwrap();
    let url = format!("/api/authors/{author_id}/profile");

    let first = get_json(&app, &url, &adult_cookie).await;
    assert_eq!(first["bio"], "A short biography.");
    assert_eq!(first["birthDate"], "1900");
    assert_eq!(first["sourceUrl"], "https://openlibrary.org/authors/OL123A");
    assert_eq!(get_json(&app, &url, &adult_cookie).await, first);
    assert_eq!(
        provider.author_profile_calls(),
        1,
        "fresh profile uses the shared cache"
    );
    let missing_id: i64 = sqlx::query_scalar(
        "INSERT INTO authors (name, normalized_name) VALUES ('Unlisted Author', 'unlisted author') RETURNING id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    bokhylle_server::external_ids::link_author(&app.state.db, missing_id, "openlibrary", "OL789A")
        .await
        .unwrap();
    let missing_url = format!("/api/authors/{missing_id}/profile");
    assert!(get_json(&app, &missing_url, &adult_cookie).await.is_null());
    assert!(get_json(&app, &missing_url, &adult_cookie).await.is_null());
    assert_eq!(provider.author_profile_calls(), 2, "misses are cached");

    let local_id: i64 = sqlx::query_scalar(
        "INSERT INTO authors (name, normalized_name) VALUES ('Local Author', 'local author') RETURNING id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    let local_profile = get_json(
        &app,
        &format!("/api/authors/{local_id}/profile"),
        &adult_cookie,
    )
    .await;
    assert_eq!(local_profile["bio"], "A local author's biography.");
    assert_eq!(
        bokhylle_server::external_ids::author_olid(&app.state.db, local_id)
            .await
            .unwrap()
            .as_deref(),
        Some("OL456A"),
        "an exact match is linked for subsequent visits"
    );
    assert_eq!(provider.author_profile_calls(), 3);
    assert_eq!(
        get(&app, &url, &child_cookie).await.status(),
        StatusCode::FORBIDDEN
    );

    let book_id: i64 = sqlx::query_scalar(
        "INSERT INTO books (title, normalized_title) VALUES ('Example Book', 'example book') RETURNING id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO book_authors (book_id, author_id) VALUES (?, ?)")
        .bind(book_id)
        .bind(author_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let edition_id: i64 = sqlx::query_scalar(
        "INSERT INTO editions (book_id, title) VALUES (?, 'Example Book') RETURNING id",
    )
    .bind(book_id)
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO book_files (edition_id, path, format, size, sha256)
         VALUES (?, '/library/example.epub', 'epub', 1, 'example-hash')",
    )
    .bind(edition_id)
    .execute(&app.state.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO user_books (user_id, book_id) VALUES (?, ?)")
        .bind(child.id)
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    assert_eq!(
        get(&app, &url, &child_cookie).await.status(),
        StatusCode::FORBIDDEN,
        "author routes remain closed to children even when a book is on their shelf"
    );

    sqlx::query(
        "UPDATE metadata_cache SET expires_at = 0 WHERE key = 'author-profile:openlibrary:OL123A'",
    )
    .execute(&app.state.db)
    .await
    .unwrap();
    provider.set_failing(true);
    assert_eq!(
        get_json(&app, &url, &adult_cookie).await,
        first,
        "stale biography survives an outage"
    );
    assert_eq!(provider.author_profile_calls(), 4);
}

#[tokio::test]
async fn admins_can_edit_and_delete_books() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 3).unwrap();

    let test_app = common::test_app_with_library_root(library_dir.path().to_path_buf()).await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;
    assert_eq!(trigger_scan(&test_app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&test_app, &cookie).await;

    let books = get_json(&test_app, "/api/books?pageSize=50", &cookie).await;
    let book = books["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|book| book["title"] == "Project Hail Mary")
        .unwrap();
    let book_id = book["id"].as_i64().unwrap();

    // metadata edit refreshes the row and the search index
    let response = send(
        &test_app,
        "PUT",
        &format!("/api/admin/books/{book_id}"),
        &cookie,
        Some(json!({
            "title": "Project Hail Mary (Edited)",
            "authors": ["Andy Weir", "Editor Person"],
            "description": "A rescue mission.",
            "language": "en",
            "publicationYear": 2022
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let detail = get_json(&test_app, &format!("/api/books/{book_id}"), &cookie).await;
    assert_eq!(detail["title"], "Project Hail Mary (Edited)");
    assert_eq!(detail["authors"].as_array().unwrap().len(), 2);
    assert_eq!(detail["description"], "A rescue mission.");
    assert_eq!(detail["editions"][0]["publicationYear"], 2022);
    // Author refs carry the durable ids the UI links to, in author order.
    let refs = detail["authorRefs"].as_array().unwrap();
    assert_eq!(refs.len(), 2, "{detail}");
    assert_eq!(refs[0]["name"], "Andy Weir");
    assert_eq!(refs[1]["name"], "Editor Person");
    let author_id: i64 = sqlx::query_scalar("SELECT id FROM authors WHERE name = 'Andy Weir'")
        .fetch_one(&test_app.state.db)
        .await
        .unwrap();
    assert_eq!(refs[0]["id"], author_id);
    let author_page = get_json(&test_app, &format!("/api/authors/{author_id}"), &cookie).await;
    assert!(
        author_page["books"]
            .as_array()
            .unwrap()
            .iter()
            .any(|book| book["id"] == book_id),
        "the linked author page lists the book: {author_page}"
    );

    let search = get_json(&test_app, "/api/books/search?q=edited", &cookie).await;
    assert!(
        search
            .as_array()
            .unwrap()
            .iter()
            .any(|book| book["id"] == book_id),
        "edited title should be searchable: {search}"
    );

    // a non-admin cannot touch the book
    test_app
        .state
        .auth
        .create_user("bob", "password123", Role::User)
        .await
        .unwrap();
    let bob_cookie = common::login(&test_app, "bob", "password123").await;
    let response = send(
        &test_app,
        "DELETE",
        &format!("/api/admin/books/{book_id}"),
        &bob_cookie,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    // deleting one file removes it from disk but keeps the book
    let file_id = detail["files"][0]["id"].as_i64().unwrap();
    let file_path: String = sqlx::query_scalar("SELECT f.path FROM book_files f WHERE f.id = ?")
        .bind(file_id)
        .fetch_one(&test_app.state.db)
        .await
        .unwrap();
    let response = send(
        &test_app,
        "DELETE",
        &format!("/api/admin/books/{book_id}/files/{file_id}"),
        &cookie,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(!std::path::Path::new(&file_path).exists());

    let detail = get_json(&test_app, &format!("/api/books/{book_id}"), &cookie).await;
    assert!(detail["files"].as_array().unwrap().is_empty());

    // deleting the book removes the row and is visible as 404
    let response = send(
        &test_app,
        "DELETE",
        &format!("/api/admin/books/{book_id}"),
        &cookie,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = get(&test_app, &format!("/api/books/{book_id}"), &cookie).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn covers_fall_back_to_the_metadata_provider() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 2).unwrap();

    let metadata = Arc::new(FakeMetadataProvider::new(vec![]));
    metadata.set_cover(vec![0xFFu8; 4096]);

    let test_app = common::test_app_full(
        library_dir.path().to_path_buf(),
        metadata,
        Arc::new(FakeIndexerProvider::default()),
        Arc::new(FakeDownloadProvider::default()),
    )
    .await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;
    assert_eq!(trigger_scan(&test_app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&test_app, &cookie).await;

    let books = get_json(&test_app, "/api/books", &cookie).await;
    let hail_mary = books["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|book| book["title"] == "Project Hail Mary")
        .expect("Project Hail Mary indexed");
    let book_id = hail_mary["id"].as_i64().unwrap();

    // fixture covers are 1x1 stubs, so the provider fallback is used
    let response = get(&test_app, &format!("/api/books/{book_id}/cover"), &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/jpeg"
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(body.len() >= 4096);
}

#[tokio::test]
async fn catalogue_cover_repairs_missing_artwork_without_an_isbn_and_respects_manual_clear() {
    let library = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library.path(), 1).unwrap();
    let metadata = Arc::new(FakeMetadataProvider::new(vec![]));
    let artwork = vec![0xFF; 4096];
    metadata.set_cover(artwork.clone());
    let app = common::test_app_full(
        library.path().to_path_buf(),
        metadata,
        Arc::new(FakeIndexerProvider::default()),
        Arc::new(FakeDownloadProvider::default()),
    )
    .await;
    app.state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&app, "reader", "password123").await;
    assert_eq!(trigger_scan(&app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&app, &cookie).await;
    let book_id: i64 = sqlx::query_scalar("SELECT id FROM books WHERE title = 'Project Hail Mary'")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    sqlx::query("UPDATE editions SET isbn10 = NULL, isbn13 = NULL WHERE book_id = ?")
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let missing = app.state.paths.config_dir.join("missing-cover.jpg");
    sqlx::query("UPDATE books SET cover_path = ? WHERE id = ?")
        .bind(missing.to_string_lossy().as_ref())
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO book_cover_sources (book_id, provider, cover_id) VALUES (?, 'fake', 'saved-cover')").bind(book_id).execute(&app.state.db).await.unwrap();
    let response = get(&app, &format!("/api/books/{book_id}/cover"), &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(bytes.as_ref(), artwork);
    let path: String = sqlx::query_scalar("SELECT cover_path FROM books WHERE id = ?")
        .bind(book_id)
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_ne!(path, missing.to_string_lossy());
    assert_eq!(std::fs::read(&path).unwrap(), artwork);

    sqlx::query("UPDATE books SET cover_path = NULL WHERE id = ?")
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    sqlx::query("UPDATE book_metadata_fields SET manual = 1 WHERE book_id = ? AND field = 'cover'")
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let response = get(&app, &format!("/api/books/{book_id}/cover"), &cookie).await;
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/svg+xml"
    );
    let path: Option<String> = sqlx::query_scalar("SELECT cover_path FROM books WHERE id = ?")
        .bind(book_id)
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert!(
        path.is_none(),
        "a manually cleared cover must remain cleared"
    );
}

#[tokio::test]
async fn older_book_recovers_embedded_cover_only_inside_the_library() {
    use std::io::{Read, Write};
    let library = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(library.path(), 1).unwrap();
    let epub = files
        .iter()
        .find(|path| path.extension().is_some_and(|ext| ext == "epub"))
        .unwrap();
    let mut original = zip::ZipArchive::new(std::fs::File::open(epub).unwrap()).unwrap();
    let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut artwork = Vec::new();
    for index in 0..original.len() {
        let mut entry = original.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name().unwrap() == "OEBPS/cover.png" {
            bytes.resize(4096, 0);
            artwork = bytes.clone();
        }
        output
            .start_file(
                entry.name().unwrap(),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert_eq!(artwork.len(), 4096);
    std::fs::write(epub, output.finish().unwrap().into_inner()).unwrap();
    std::fs::copy(
        epub,
        library
            .path()
            .join("duplicates")
            .join(epub.file_name().unwrap()),
    )
    .unwrap();
    let app = common::test_app_with_library_root(library.path().to_path_buf()).await;
    app.state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&app, "reader", "password123").await;
    assert_eq!(trigger_scan(&app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&app, &cookie).await;
    let book_id: i64 = sqlx::query_scalar("SELECT id FROM books WHERE title = 'Project Hail Mary'")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    sqlx::query("UPDATE books SET cover_path = NULL WHERE id = ?")
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let response = get(&app, &format!("/api/books/{book_id}/cover"), &cookie).await;
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );
    assert_eq!(
        to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .as_ref(),
        artwork
    );
    let saved: String = sqlx::query_scalar("SELECT cover_path FROM books WHERE id = ?")
        .bind(book_id)
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(std::fs::read(saved).unwrap(), artwork);

    let outside = tempfile::tempdir().unwrap();
    let file_ids: Vec<i64> = sqlx::query_scalar(
        "SELECT f.id FROM book_files f JOIN editions e ON e.id = f.edition_id WHERE e.book_id = ?",
    )
    .bind(book_id)
    .fetch_all(&app.state.db)
    .await
    .unwrap();
    for file_id in file_ids {
        let outside_epub = outside.path().join(format!("{file_id}.epub"));
        std::fs::copy(epub, &outside_epub).unwrap();
        sqlx::query("UPDATE book_files SET path = ? WHERE id = ?")
            .bind(outside_epub.to_string_lossy().as_ref())
            .bind(file_id)
            .execute(&app.state.db)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE books SET cover_path = NULL WHERE id = ?")
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    sqlx::query("UPDATE editions SET isbn10 = NULL, isbn13 = NULL WHERE book_id = ?")
        .bind(book_id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let response = get(&app, &format!("/api/books/{book_id}/cover"), &cookie).await;
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/svg+xml"
    );
}

#[tokio::test]
async fn facets_and_filters_reflect_the_library() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 12).unwrap();

    let test_app = common::test_app_with_library_root(library_dir.path().to_path_buf()).await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;
    assert_eq!(trigger_scan(&test_app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&test_app, &cookie).await;

    let all = get_json(&test_app, "/api/books?pageSize=100", &cookie).await;
    let total = all["total"].as_u64().unwrap();

    let facets = get_json(&test_app, "/api/books/facets?scope=household", &cookie).await;
    let formats = facets["formats"].as_array().unwrap();
    let pdf = formats
        .iter()
        .find(|facet| facet["value"] == "pdf")
        .expect("pdf format facet");
    let epub = formats
        .iter()
        .find(|facet| facet["value"] == "epub")
        .expect("epub format facet");
    assert!(pdf["count"].as_u64().unwrap() > 0);
    assert!(epub["count"].as_u64().unwrap() > 0);
    assert_eq!(
        pdf["count"].as_u64().unwrap() + epub["count"].as_u64().unwrap(),
        total,
    );

    let filtered = get_json(&test_app, "/api/books?format=pdf&pageSize=100", &cookie).await;
    assert_eq!(
        filtered["total"].as_u64().unwrap(),
        pdf["count"].as_u64().unwrap(),
    );

    let language = facets["languages"]
        .as_array()
        .unwrap()
        .first()
        .expect("language facet");
    let language_value = language["value"].as_str().unwrap();
    let by_language = get_json(
        &test_app,
        &format!("/api/books?language={language_value}&pageSize=100"),
        &cookie,
    )
    .await;
    assert_eq!(
        by_language["total"].as_u64().unwrap(),
        language["count"].as_u64().unwrap(),
    );

    let series = facets["series"]
        .as_array()
        .unwrap()
        .first()
        .expect("series facet");
    let series_value = series["value"].as_str().unwrap();
    let by_series = get_json(
        &test_app,
        &format!(
            "/api/books?series={}&pageSize=100",
            series_value.replace(' ', "%20")
        ),
        &cookie,
    )
    .await;
    assert_eq!(
        by_series["total"].as_u64().unwrap(),
        series["count"].as_u64().unwrap(),
    );
}

// Use an isolated, single-book root so the generated duplicate and malformed
// EPUB fixtures do not affect the identity checks.
async fn scan_one_epub(
    root: &std::path::Path,
    source: &std::path::Path,
) -> (common::TestApp, String, String) {
    std::fs::copy(source, root.join("sample.epub")).unwrap();
    let app = common::test_app_with_library_root(root.to_path_buf()).await;
    app.state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&app, "reader", "password123").await;
    let scan = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(scan.indexed, 1);
    let (book, file): (i64, i64) = sqlx::query_as(
        "SELECT e.book_id, f.id FROM book_files f JOIN editions e ON e.id=f.edition_id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    let url = format!("/api/books/{book}/files/{file}/content");
    let initial = get(&app, &url, &cookie).await;
    assert_eq!(initial.status(), StatusCode::OK);
    let bytes = to_bytes(initial.into_body(), 1024 * 1024).await.unwrap();
    assert_eq!(bytes.as_ref(), std::fs::read(source).unwrap());
    (app, cookie, url)
}

#[tokio::test]
async fn storage_regression_move_preserves_the_existing_reader_url() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, url) = scan_one_epub(root.path(), &files[0]).await;
    let destination = root.path().join("new");
    std::fs::create_dir(&destination).unwrap();
    std::fs::rename(
        root.path().join("sample.epub"),
        destination.join("moved.epub"),
    )
    .unwrap();

    for _ in 0..2 {
        let scan = bokhylle_server::library::index_library(&app.state)
            .await
            .unwrap();
        assert_eq!(scan.errors, 0);
        let response = get(&app, &url, &cookie).await;
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "a move broke the reader URL after {scan:?}"
        );
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        assert_eq!(bytes.as_ref(), std::fs::read(&files[0]).unwrap());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM book_files")
            .fetch_one(&app.state.db)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }
}

#[tokio::test]
async fn storage_regression_replacement_cannot_serve_a_different_work_as_the_old_book() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 2).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, url) = scan_one_epub(root.path(), &files[0]).await;
    let original = std::fs::read(&files[0]).unwrap();
    let replacement = std::fs::read(&files[1]).unwrap();
    // Force the changed-file branch even with whole-second mtime resolution.
    assert_ne!(original.len(), replacement.len());
    std::fs::write(root.path().join("sample.epub"), &replacement).unwrap();

    for _ in 0..2 {
        let scan = bokhylle_server::library::index_library(&app.state)
            .await
            .unwrap();
        let response = get(&app, &url, &cookie).await;
        match response.status() {
            StatusCode::NOT_FOUND | StatusCode::GONE | StatusCode::CONFLICT => {}
            StatusCode::OK => {
                let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
                assert!(
                    bytes.as_ref() == original,
                    "the original book URL served another work after {scan:?}"
                );
            }
            status => panic!("unexpected reader response {status}"),
        }
    }
}

#[tokio::test]
async fn scans_library_and_serves_library_api() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 10).unwrap();

    let test_app = common::test_app_with_library_root(library_dir.path().to_path_buf()).await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;

    assert_eq!(trigger_scan(&test_app, &cookie).await, StatusCode::ACCEPTED);

    let status = wait_for_scan(&test_app, &cookie).await;
    let summary = &status["summary"];
    assert!(summary["filesFound"].as_u64().unwrap() >= 11);
    assert!(summary["indexed"].as_u64().unwrap() >= 11);
    assert!(summary["duplicates"].as_u64().unwrap() >= 1);
    assert!(summary["errors"].as_u64().unwrap() >= 1);

    let books = get_json(&test_app, "/api/books", &cookie).await;
    let total = books["total"].as_u64().unwrap();
    assert!(total >= 11);

    let items = books["items"].as_array().unwrap();
    let hail_mary = items
        .iter()
        .find(|book| book["title"] == "Project Hail Mary")
        .expect("Project Hail Mary should be indexed");
    assert_eq!(hail_mary["authors"][0], "Andy Weir");
    assert_eq!(hail_mary["language"], "en");
    // fixtures embed a 1x1 stub cover, which is treated as missing
    assert_eq!(hail_mary["hasCover"], false);

    let search = get_json(&test_app, "/api/books/search?q=project+hail", &cookie).await;
    assert!(
        search
            .as_array()
            .unwrap()
            .iter()
            .any(|book| book["title"] == "Project Hail Mary")
    );

    let book_id = hail_mary["id"].as_i64().unwrap();
    let detail = get_json(&test_app, &format!("/api/books/{book_id}"), &cookie).await;
    assert_eq!(detail["publicationYear"], 2021);
    assert_eq!(detail["editions"][0]["isbn13"], "9780593135204");
    assert_eq!(detail["editions"][0]["unknown"], false);
    assert_eq!(detail["files"][0]["format"], "epub");

    let cover = get(&test_app, &format!("/api/books/{book_id}/cover"), &cookie).await;
    assert_eq!(cover.status(), StatusCode::OK);
    assert_eq!(
        cover.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/svg+xml"
    );

    let file_id = detail["files"][0]["id"].as_i64().unwrap();
    let download = get(
        &test_app,
        &format!("/api/books/{book_id}/files/{file_id}/download"),
        &cookie,
    )
    .await;
    assert_eq!(download.status(), StatusCode::OK);
    let disposition = download
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(disposition.contains("Project Hail Mary - Andy Weir.epub"));

    let authors = get_json(&test_app, "/api/authors?scope=household", &cookie).await;
    let andy_weir = authors
        .as_array()
        .unwrap()
        .iter()
        .find(|author| author["name"] == "Andy Weir")
        .unwrap();
    assert_eq!(andy_weir["bookCount"], 1);

    let author_id = andy_weir["id"].as_i64().unwrap();
    let author = get_json(
        &test_app,
        &format!("/api/authors/{author_id}?scope=household"),
        &cookie,
    )
    .await;
    assert_eq!(author["books"][0]["title"], "Project Hail Mary");

    let recent = get_json(
        &test_app,
        "/api/books/recent?limit=5&scope=household",
        &cookie,
    )
    .await;
    assert_eq!(recent.as_array().unwrap().len(), 5);

    let highlights = get_json(
        &test_app,
        "/api/books/highlights?limit=4&scope=household",
        &cookie,
    )
    .await;
    assert_eq!(highlights.as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn first_real_file_replaces_an_old_work_placeholder_language() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 1).unwrap();
    let test_app = common::test_app_with_library_root(library_dir.path().to_path_buf()).await;
    let book_id = bokhylle_server::library::import_metadata::upsert_book_from_metadata(
        &test_app.state.db,
        &MetadataResult {
            provider: "openlibrary".to_string(),
            provider_key: "/works/OLHAILMARYW".to_string(),
            title: "Project Hail Mary".to_string(),
            authors: vec!["Andy Weir".to_string()],
            language: Some("ru".to_string()),
            languages: vec!["ru".to_string(), "en".to_string()],
            year: Some(1999),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    // This is how the previous adapter stored its arbitrary first edition.
    sqlx::query("UPDATE books SET language = 'ru' WHERE id = ?")
        .bind(book_id)
        .execute(&test_app.state.db)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE editions SET language = 'ru', publication_year = 1999,
         isbn13 = '9780593135204', is_unknown = 0 WHERE book_id = ?",
    )
    .bind(book_id)
    .execute(&test_app.state.db)
    .await
    .unwrap();

    test_app
        .state
        .auth
        .create_user("scanner", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "scanner", "password123").await;
    assert_eq!(trigger_scan(&test_app, &cookie).await, StatusCode::ACCEPTED);
    wait_for_scan(&test_app, &cookie).await;

    let detail = get_json(&test_app, &format!("/api/books/{book_id}"), &cookie).await;
    assert_eq!(detail["language"], "en");
    assert_eq!(detail["publicationYear"], 2021);
    assert_eq!(detail["editions"][0]["language"], "en");
    assert_eq!(detail["editions"][0]["publicationYear"], 2021);
    assert_eq!(detail["files"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn rescan_is_idempotent() {
    let library_dir = tempfile::tempdir().unwrap();
    bokhylle_library::fixtures::generate_library(library_dir.path(), 5).unwrap();

    let test_app = common::test_app_with_library_root(library_dir.path().to_path_buf()).await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;

    trigger_scan(&test_app, &cookie).await;
    wait_for_scan(&test_app, &cookie).await;
    let first_total = get_json(&test_app, "/api/books", &cookie).await["total"]
        .as_u64()
        .unwrap();

    trigger_scan(&test_app, &cookie).await;
    let status = wait_for_scan(&test_app, &cookie).await;

    assert_eq!(status["summary"]["indexed"].as_u64().unwrap(), 0);
    assert!(status["summary"]["skipped"].as_u64().unwrap() >= 5);

    let second_total = get_json(&test_app, "/api/books", &cookie).await["total"]
        .as_u64()
        .unwrap();
    assert_eq!(first_total, second_total);
}

#[tokio::test]
async fn library_requires_authentication_and_handles_missing_books() {
    let test_app = common::test_app().await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::User)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;

    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/books")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let response = get(&test_app, "/api/books/424242", &cookie).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["code"], "not_found");
}

#[tokio::test]
async fn scan_requires_admin_role() {
    let test_app = common::test_app().await;
    test_app
        .state
        .auth
        .create_user("reader", "password123", Role::User)
        .await
        .unwrap();
    let cookie = common::login(&test_app, "reader", "password123").await;

    assert_eq!(
        trigger_scan(&test_app, &cookie).await,
        StatusCode::FORBIDDEN
    );
    let status = "/api/library/scan/status";
    assert!(
        get_json(&test_app, status, &cookie)
            .await
            .get("libraryFolder")
            .is_none()
    );
    test_app
        .state
        .auth
        .create_user("owner", "password123", Role::Admin)
        .await
        .unwrap();
    let admin = common::login(&test_app, "owner", "password123").await;
    assert_eq!(
        get_json(&test_app, status, &admin).await["libraryFolder"],
        test_app.state.paths.library_root.display().to_string()
    );
}

#[tokio::test]
async fn search_ranks_titles_and_includes_series_once_with_filters() {
    let app = common::test_app().await;
    app.state
        .auth
        .create_user("reader", "password123", Role::Admin)
        .await
        .unwrap();
    let cookie = common::login(&app, "reader", "password123").await;
    sqlx::raw_sql(
        "INSERT INTO books (id, title, normalized_title, series) VALUES
             (1, 'Tide', 'tide', 'Tide Stories'),
             (2, 'Foam', 'foam', 'Tide Stories'),
             (3, 'Tide Pool', 'tide pool', NULL),
             (4, 'Tide Chart', 'tide chart', NULL);
         INSERT INTO editions (id, book_id, title) SELECT id, id, title FROM books;
         INSERT INTO books_fts (rowid, title, author) SELECT id, title, '' FROM books;
         INSERT INTO book_files (edition_id, path, format, size, sha256)
             SELECT id, title || '.epub', 'epub', 512, printf('%064d', id)
             FROM books WHERE id IN (1, 2, 3);
         INSERT INTO user_books (user_id, book_id)
             SELECT id, 2 FROM users WHERE username = 'reader';",
    )
    .execute(&app.state.db)
    .await
    .unwrap();

    for (query, expected) in [
        ("q=tide", vec![1, 3, 2]),
        ("q=TIDE&limit=2", vec![1, 3]),
        ("q=tide&mine=true", vec![2]),
        ("q=tide&series=Tide+Stories", vec![1, 2]),
        ("q=tide&format=pdf", vec![]),
        ("q=stor", vec![2, 1]),
    ] {
        let result = get_json(&app, &format!("/api/books/search?{query}"), &cookie).await;
        let ids: Vec<_> = result
            .as_array()
            .unwrap()
            .iter()
            .map(|book| book["id"].as_i64().unwrap())
            .collect();
        assert_eq!(ids, expected, "{query}");
    }
}

#[tokio::test]
async fn replacement_review_is_admin_only_private_and_bound_to_the_changed_bytes() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 2).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, admin, original_url) = scan_one_epub(root.path(), &files[0]).await;
    app.state
        .auth
        .create_user("kid", "password123", Role::User)
        .await
        .unwrap();
    let kid = common::login(&app, "kid", "password123").await;
    sqlx::raw_sql(
        "UPDATE users SET profile_type='child' WHERE username='kid';
        INSERT INTO user_books(user_id,book_id) SELECT id,1 FROM users WHERE username='kid';",
    )
    .execute(&app.state.db)
    .await
    .unwrap();
    assert_eq!(
        get(&app, &original_url, &kid).await.status(),
        StatusCode::OK
    );
    let target = root.path().join("sample.epub");
    std::fs::copy(&files[1], &target).unwrap();
    let result = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(result.needs_review, 1);
    let health = get_json(&app, "/api/admin/library-health", &admin).await;
    let issue = &health["fileIssues"][0];
    let resolve = format!("/api/admin/library-health/files/{}", issue["fileId"]);
    let decision = json!({"action":"separate","sha256":issue["replacementSha256"]});
    assert_eq!(
        send(&app, "POST", &resolve, &kid, Some(decision.clone()))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            &app,
            "POST",
            &resolve,
            &admin,
            Some(json!({"action":"revision","sha256":issue["replacementSha256"]}))
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    std::fs::copy(&files[0], &target).unwrap();
    assert_eq!(
        send(&app, "POST", &resolve, &admin, Some(decision.clone()))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    std::fs::copy(&files[1], &target).unwrap();
    assert_eq!(
        send(&app, "POST", &resolve, &admin, Some(decision))
            .await
            .status(),
        StatusCode::OK
    );
    let (new_book, new_file): (i64, i64) = sqlx::query_as(
        "SELECT e.book_id, f.id FROM available_book_files f JOIN editions e ON f.edition_id=e.id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    assert_ne!(new_book, 1);
    assert_ne!(new_file, 1);
    let url = format!("/api/books/{new_book}/files/{new_file}/content");
    assert_eq!(get(&app, &url, &admin).await.status(), StatusCode::OK);
    assert_ne!(get(&app, &url, &kid).await.status(), StatusCode::OK);
    assert_ne!(
        get(&app, &original_url, &kid).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        get_json(&app, "/api/admin/library-health", &admin).await["fileIssues"],
        json!([])
    );
}

#[tokio::test]
async fn same_size_replacement_is_hidden_until_original_returns() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, url) = scan_one_epub(root.path(), &files[0]).await;
    let target = root.path().join("sample.epub");
    let old = std::fs::metadata(&target).unwrap().modified().unwrap();
    let mut different = std::fs::read(&target).unwrap();
    different[0] ^= 1;
    std::fs::write(&target, different).unwrap();
    std::fs::File::open(&target)
        .unwrap()
        .set_modified(old)
        .unwrap();
    // Opening and saving must stop even before the next scan. The file is
    // still the same length and reports its original modification time.
    for endpoint in ["content", "download", "position"] {
        let request = url.replace("content", endpoint);
        assert_eq!(
            get(&app, &request, &cookie).await.status(),
            StatusCode::CONFLICT,
            "{endpoint}"
        );
    }
    let result = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(result.needs_review, 1);
    assert_eq!(
        get(&app, &url, &cookie).await.status(),
        StatusCode::NOT_FOUND
    );
    std::fs::copy(&files[0], &target).unwrap();
    bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(get(&app, &url, &cookie).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn scan_keeps_a_real_duplicate_and_ambiguous_moves_distinct() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, url) = scan_one_epub(root.path(), &files[0]).await;
    std::fs::copy(&files[0], root.path().join("copy.epub")).unwrap();
    let result = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!((result.moved, result.duplicates), (0, 1));
    std::fs::rename(
        root.path().join("sample.epub"),
        root.path().join("move.epub"),
    )
    .unwrap();
    let result = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!((result.moved, result.duplicates), (0, 2));
    std::fs::remove_file(root.path().join("copy.epub")).unwrap();
    let result = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(result.moved, 1);
    assert_eq!(get(&app, &url, &cookie).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn interrupted_deletion_never_unlinks_a_replacement_and_can_be_retried() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 2).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, url) = scan_one_epub(root.path(), &files[0]).await;
    let path = root.path().join("sample.epub");
    sqlx::query("UPDATE book_files SET delete_scope='book'")
        .execute(&app.state.db)
        .await
        .unwrap();
    std::fs::copy(&files[1], &path).unwrap();
    bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(
        get(&app, &url, &cookie).await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(&app, "DELETE", "/api/admin/books/1", &cookie, None)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        std::fs::read(&files[1]).unwrap()
    );
    let issue = &get_json(&app, "/api/admin/library-health", &cookie).await["fileIssues"][0];
    assert_eq!(issue["deleteScope"], "book");
    std::fs::copy(&files[0], &path).unwrap();
    assert_eq!(
        send(&app, "DELETE", "/api/admin/books/1", &cookie, None)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert!(!path.exists());
    assert_eq!(
        bokhylle_server::library::index_library(&app.state)
            .await
            .unwrap()
            .indexed,
        0
    );
}

#[cfg(unix)]
#[tokio::test]
async fn failed_unlink_retains_the_record_until_retry() {
    use std::os::unix::fs::PermissionsExt;
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, _url) = scan_one_epub(root.path(), &files[0]).await;
    let path = root.path().join("sample.epub");
    let perms = std::fs::metadata(root.path()).unwrap().permissions();
    std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let response = send(&app, "DELETE", "/api/admin/books/1/files/1", &cookie, None).await;
    std::fs::set_permissions(root.path(), perms).unwrap();
    // Privileged users can unlink even in read-only directories.
    if !path.exists() {
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        return;
    }
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        get_json(&app, "/api/admin/library-health", &cookie).await["fileIssues"][0]["deleteScope"],
        "file"
    );
    assert_eq!(
        send(&app, "DELETE", "/api/admin/books/1/files/1", &cookie, None)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert!(!path.exists());
    assert!(
        get_json(&app, "/api/books/1", &cookie).await["files"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn paged_search_preserves_scope_order_totals_and_author_preview() {
    let app = common::test_app().await;
    for (name, role) in [
        ("parent", Role::Admin),
        ("adult", Role::User),
        ("child", Role::User),
    ] {
        app.state
            .auth
            .create_user(name, "password123", role)
            .await
            .unwrap();
    }
    let parent = common::login(&app, "parent", "password123").await;
    let adult = common::login(&app, "adult", "password123").await;
    let child = common::login(&app, "child", "password123").await;
    sqlx::raw_sql(
        "UPDATE users SET profile_type='child' WHERE username='child';
         WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM numbers WHERE n<101)
         INSERT INTO books (id,title,normalized_title,created_at)
          SELECT n, 'Atlas ' || n, 'atlas ' || n, 42 FROM numbers;
         UPDATE books SET title = '海 Atlas', normalized_title='海 atlas' WHERE id=1;
         UPDATE books SET title = 'Åska Atlas', normalized_title='aska atlas' WHERE id=2;
         INSERT INTO editions (id, book_id, title) SELECT id, id, title FROM books;
         INSERT INTO books_fts (rowid, title, author) SELECT id, title, '' FROM books;
         INSERT INTO authors (id,name,normalized_name) SELECT id,'Writer ' || id,'writer ' || id FROM books;
         INSERT INTO book_authors (book_id,author_id) SELECT id,id FROM books;
         INSERT INTO book_files (edition_id, path, format, size, sha256)
            SELECT id, title, CASE WHEN id<=50 THEN 'pdf' ELSE 'epub' END, 55, printf('%064d', id) FROM books;
         INSERT INTO user_books (user_id,book_id) SELECT u.id,b.id FROM users u CROSS JOIN books b
            WHERE u.username='child' AND b.id <= 51;"
    ).execute(&app.state.db).await.unwrap();

    let mut ids = Vec::new();
    for page in 1..=5 {
        let result = get_json(
            &app,
            &format!("/api/books?q=atlas&page={page}&pageSize=24"),
            &parent,
        )
        .await;
        assert_eq!(result["total"], 101);
        assert_eq!(result["page"], page);
        assert_eq!(result["pageSize"], 24);
        ids.extend(
            result["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["id"].as_i64().unwrap()),
        );
    }
    assert_eq!(ids.len(), 101);
    let legacy = get_json(&app, "/api/books/search?q=atlas&limit=100", &parent).await;
    let legacy: Vec<_> = legacy
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_i64().unwrap())
        .collect();
    assert_eq!(legacy, ids[..100]);
    ids.sort();
    assert_eq!(ids, (1..=101).collect::<Vec<_>>());

    for (query, total, size) in [
        ("q=atlas&format=pdf&pageSize=50", 50, 50),
        ("q=atlas&format=epub&pageSize=50&page=2", 51, 1),
        ("q=atlas&mine=true", 0, 0),
        ("q=atlas&pageSize=100&page=2", 101, 1),
        ("q=atlas&page=9223372036854775807", 101, 0),
        ("q=atlas&format=cbz", 0, 0),
        ("q=atlas&letter=%E6%B5%B7", 1, 1),
        ("sort=title&letter=%C3%85", 100, 24),
    ] {
        let result = get_json(&app, &format!("/api/books?{query}"), &parent).await;
        assert_eq!(result["total"], total, "{query}");
        assert_eq!(result["items"].as_array().unwrap().len(), size, "{query}");
    }
    let kid_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username='child'")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    let url = format!("/api/books?q=atlas&user={kid_id}&pageSize=50&page=2");
    assert_eq!(get_json(&app, &url, &parent).await["total"], 51);
    assert_eq!(
        get(&app, &url, &adult).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        get_json(&app, "/api/books?q=atlas&mine=false&user=1", &child).await["total"],
        51
    );
    let authors = get_json(&app, "/api/authors?scope=household&limit=16", &parent).await;
    assert_eq!(authors.as_array().unwrap().len(), 16);
    let all = get_json(&app, "/api/authors?scope=household", &parent).await;
    assert_eq!(all.as_array().unwrap().len(), 101);
    assert_eq!(authors.as_array().unwrap(), &all.as_array().unwrap()[..16]);
}

#[tokio::test]
async fn series_preview_repairs_only_matching_automatic_epubs_and_rechecks_locks() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 6).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, admin, _) = scan_one_epub(root.path(), &files[5]).await;
    let db = &app.state.db;
    std::fs::copy(&files[1], root.path().join("standalone.epub")).unwrap();
    bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    app.state
        .auth
        .create_user("member", "password123", Role::User)
        .await
        .unwrap();
    let member = common::login(&app, "member", "password123").await;
    let url = "/api/admin/library-health/series";
    assert_eq!(
        get(&app, url, &member).await.status(),
        StatusCode::FORBIDDEN
    );
    let fresh = get_json(&app, url, &admin).await;
    assert_eq!(fresh["checked"], 1);
    assert_eq!(fresh["changes"], json!([]));

    // A legacy extraction used the last reading list for both books.
    sqlx::raw_sql(
        "UPDATE books SET series_id = NULL, series = 'Prize list', series_number = '77', series_sort_order = NULL;
         INSERT OR REPLACE INTO book_metadata_fields(book_id,field,automatic_value,source,source_key)
         SELECT e.book_id,'series',json_quote('Prize list'),'epub',f.sha256 FROM editions e JOIN book_files f ON e.id=f.edition_id;
         INSERT OR REPLACE INTO book_metadata_fields(book_id,field,automatic_value,source,source_key)
         SELECT e.book_id,'seriesNumber',json_quote('77'),'epub',f.sha256 FROM editions e JOIN book_files f ON e.id=f.edition_id;"
    ).execute(db).await.unwrap();
    let preview = get_json(&app, url, &admin).await;
    assert_eq!(preview["checked"], 2);
    assert_eq!(preview["changes"].as_array().unwrap().len(), 2);
    let correction = preview["changes"][0].clone();
    assert_eq!(
        correction["before"],
        json!({"name":"Prize list","number":"77"})
    );
    assert_eq!(
        correction["after"],
        json!({"name":"The Library Cycle","number":"6"})
    );
    let standalone = preview["changes"][1].clone();
    assert!(standalone["after"]["name"].is_null());
    assert_eq!(
        get_json(&app, &format!("{url}?after=1"), &admin).await["changes"],
        json!([standalone])
    );
    let request =
        |preview: &Value| json!({"bookId":preview["bookId"], "version":preview["version"]});
    let correction = request(&correction);
    let standalone = request(&standalone);
    assert_eq!(
        send(&app, "POST", url, &member, Some(correction.clone()))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let mut forged = correction.clone();
    forged["version"] = json!("stale");
    assert_eq!(
        send(&app, "POST", url, &admin, Some(forged)).await.status(),
        StatusCode::CONFLICT
    );
    for (lock, unlock) in [
        (
            "UPDATE books SET series_link_locked=1",
            "UPDATE books SET series_link_locked=0",
        ),
        (
            "UPDATE book_metadata_fields SET manual=1 WHERE field='seriesNumber'",
            "UPDATE book_metadata_fields SET manual=0 WHERE field='seriesNumber'",
        ),
        (
            "UPDATE book_metadata_fields SET source='unknown' WHERE field='series'",
            "UPDATE book_metadata_fields SET source='epub' WHERE field='series'",
        ),
        (
            "UPDATE series SET name='Custom list' WHERE auto_key='Prize list'",
            "UPDATE series SET name='Prize list' WHERE auto_key='Prize list'",
        ),
    ] {
        sqlx::query(lock).execute(db).await.unwrap();
        assert_eq!(get_json(&app, url, &admin).await["checked"], 0);
        assert_eq!(
            send(&app, "POST", url, &admin, Some(correction.clone()))
                .await
                .status(),
            StatusCode::CONFLICT
        );
        sqlx::query(unlock).execute(db).await.unwrap();
    }
    assert_eq!(
        send(&app, "POST", url, &admin, Some(correction.clone()))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        send(&app, "POST", url, &admin, Some(correction))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let updated = get_json(&app, "/api/books/1", &admin).await;
    assert_eq!(updated["series"], "The Library Cycle");
    assert_eq!(updated["seriesSortOrder"], 6.0);
    assert!(updated["seriesId"].is_i64());
    std::fs::copy(&files[2], root.path().join("standalone.epub")).unwrap();
    assert_eq!(
        send(&app, "POST", url, &admin, Some(standalone.clone()))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(get_json(&app, url, &admin).await["unreadable"], 1);
    std::fs::copy(&files[1], root.path().join("standalone.epub")).unwrap();
    assert_eq!(
        send(&app, "POST", url, &admin, Some(standalone))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let updated = get_json(&app, "/api/books/2", &admin).await;
    for field in ["series", "seriesNumber", "seriesId", "seriesSortOrder"] {
        assert!(updated[field].is_null(), "{field}");
    }
    assert_eq!(get_json(&app, url, &admin).await["changes"], json!([]));
}

#[tokio::test]
async fn sized_covers_are_private_bounded_and_recheck_access_after_cache_hits() {
    let root = tempfile::tempdir().unwrap();
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let (app, admin, _) = scan_one_epub(root.path(), &files[0]).await;
    let db = &app.state.db;
    app.state
        .auth
        .create_user("child", "password123", Role::User)
        .await
        .unwrap();
    let child = common::login(&app, "child", "password123").await;
    sqlx::raw_sql(
        "UPDATE users SET profile_type='child' WHERE username='child';
        INSERT INTO user_books(user_id, book_id) SELECT id,1 FROM users WHERE username='child';",
    )
    .execute(db)
    .await
    .unwrap();

    let original = app.state.paths.config_dir.join("sample.png");
    image::RgbImage::from_fn(680, 1020, |x, y| image::Rgb([x as u8, y as u8, 160]))
        .save(&original)
        .unwrap();
    sqlx::query("UPDATE books SET cover_path = ? WHERE id=1")
        .bind(original.to_str().unwrap())
        .execute(db)
        .await
        .unwrap();
    let source = std::fs::read(&original).unwrap();
    let cache = app.state.paths.config_dir.join("cache/cover-sizes");
    let url = "/api/books/1/cover";
    let small = "/api/books/1/cover?width=160";
    let raw = get(&app, url, &admin).await;
    assert_eq!(
        to_bytes(raw.into_body(), usize::MAX)
            .await
            .unwrap()
            .as_ref(),
        source
    );
    assert_eq!(
        get(&app, "/api/books/1/cover?width=512", &admin)
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let mut first = None;
    for width in [160, 320, 640] {
        let r = get(&app, &format!("{url}?width={width}"), &admin).await;
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CACHE_CONTROL], "private, no-store");
        assert_eq!(r.headers()[header::CONTENT_TYPE], "image/jpeg");
        let bytes = to_bytes(r.into_body(), usize::MAX).await.unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (width, width * 3 / 2));
        if width == 160 {
            first = Some(bytes);
        }
    }
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 3);
    let cached = get(&app, small, &child).await;
    assert_eq!(cached.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(cached.into_body(), usize::MAX).await.unwrap(),
        first.unwrap()
    );
    sqlx::query("DELETE FROM user_books WHERE book_id=1")
        .execute(db)
        .await
        .unwrap();
    assert_eq!(
        get(&app, small, &child).await.status(),
        StatusCode::NOT_FOUND
    );

    // Replacement artwork at the same path gets its own derivative. Small
    // images are never enlarged and transparency survives.
    image::RgbaImage::from_fn(100, 150, |x, y| {
        image::Rgba([x as u8, y as u8, (x * y) as u8, 120])
    })
    .save(&original)
    .unwrap();
    let small_alpha = get(&app, small, &admin).await;
    assert_eq!(small_alpha.headers()[header::CONTENT_TYPE], "image/png");
    let bytes = to_bytes(small_alpha.into_body(), usize::MAX).await.unwrap();
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!((img.width(), img.height()), (100, 150));
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 4);
    std::fs::write(original, vec![3u8; 4096]).unwrap();
    let invalid = get(&app, small, &admin).await;
    assert_eq!(invalid.headers()[header::CONTENT_TYPE], "image/svg+xml");
    assert_eq!(
        invalid.headers()[header::CACHE_CONTROL],
        "private, no-store"
    );
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 4);
}

#[tokio::test]
async fn an_unavailable_library_is_a_failed_scan_and_preserves_shelves_and_files() {
    let samples = tempfile::tempdir().unwrap();
    let fixtures = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let storage = tempfile::tempdir().unwrap();
    let mount = storage.path().join("library");
    let offline = storage.path().join("offline");
    std::fs::create_dir(&mount).unwrap();
    let (app, cookie, url) = scan_one_epub(&mount, &fixtures[0]).await;
    bokhylle_server::user_books::add(&app.state.db, 1, 1, "manual")
        .await
        .unwrap();
    std::fs::rename(&mount, &offline).unwrap();
    assert_eq!(trigger_scan(&app, &cookie).await, StatusCode::ACCEPTED);
    let status = wait_for_scan(&app, &cookie).await;
    assert!(
        status["error"]
            .as_str()
            .is_some_and(|e| e.contains("mount")),
        "{status}"
    );
    assert!(status["summary"].is_null());
    assert_eq!(
        send(&app, "DELETE", "/api/admin/books/1", &cookie, None)
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    // An empty mounted volume also cannot implicitly delete absent titles.
    std::fs::create_dir(&mount).unwrap();
    let scan = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(scan.files_found, 0);
    assert!(
        bokhylle_server::user_books::contains(&app.state.db, 1, 1)
            .await
            .unwrap()
    );
    std::fs::remove_dir(&mount).unwrap();
    std::fs::rename(&offline, &mount).unwrap();
    assert_eq!(get(&app, &url, &cookie).await.status(), StatusCode::OK);
}

async fn add_second_format(app: &common::TestApp, dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join("other-format.pdf");
    std::fs::write(&file, b"%PDF-1.4\n% Fictional sample\n%%EOF").unwrap();
    sqlx::query(
        "INSERT INTO book_files(edition_id,path,format,size,sha256)
                 SELECT edition_id,?,'pdf',?,? FROM book_files WHERE id=1",
    )
    .bind(file.to_str().unwrap())
    .bind(file.metadata().unwrap().len() as i64)
    .bind(bokhylle_server::library::hash_file(&file).unwrap())
    .execute(&app.state.db)
    .await
    .unwrap();
    file
}

#[tokio::test]
async fn accepting_a_revision_preserves_the_other_format_and_retires_old_sends_and_locators() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, url) = scan_one_epub(root.path(), &files[0]).await;
    let _pdf = add_second_format(&app, root.path()).await;
    sqlx::raw_sql("INSERT INTO browser_reading_positions(user_id,book_file_id,sha256,format,locator,percentage,revision)
        SELECT 1,id,sha256,format,'2',0.3,1 FROM book_files;
        INSERT INTO user_books(user_id,book_id) VALUES (1,1);
        UPDATE books SET description='Manual correction' WHERE id=1;
        UPDATE book_metadata_fields SET manual=1 WHERE book_id=1 AND field='description';
        INSERT INTO acquisitions(id,book_id,user_id,status,ready_file_id,ready_sha256,completion_pending)
        SELECT 'interrupted',1,1,'READY',id,sha256,1 FROM book_files WHERE id=1;
        INSERT INTO acquisition_requests(acquisition_id,user_id,deliver_on_ready) VALUES ('interrupted',1,1);")
        .execute(&app.state.db).await.unwrap();
    let target = root.path().join("sample.epub");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&target)
        .unwrap();
    let mut writer = zip::ZipWriter::new_append(file).unwrap();
    writer.set_comment("Revised print run").unwrap();
    writer.finish().unwrap();
    let digest = bokhylle_server::library::hash_file(&target).unwrap();
    let scan = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(scan.needs_review, 1);
    let other = "/api/books/1/files/2/position";
    assert_eq!(
        get_json(&app, other, &cookie).await["position"]["locator"],
        "2"
    );
    let response = send(
        &app,
        "POST",
        "/api/admin/library-health/files/1",
        &cookie,
        Some(json!({"action":"revision","sha256":digest})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let position = get_json(&app, &url.replace("content", "position"), &cookie).await;
    assert_eq!(position["sha256"], digest);
    assert!(position["position"].is_null());
    assert_eq!(
        get_json(&app, other, &cookie).await["position"]["locator"],
        "2"
    );
    assert!(
        bokhylle_server::user_books::contains(&app.state.db, 1, 1)
            .await
            .unwrap()
    );
    let status: (String, i64, i64, i64) = sqlx::query_as(
        "SELECT description,completion_pending,deliver_on_ready,
        (SELECT count(*) FROM acquisition_events WHERE event='import.follow_up.skipped')
        FROM books, acquisitions, acquisition_requests",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    assert_eq!(status, ("Manual correction".into(), 0, 0, 1));
    let repeat = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!(
        (repeat.needs_review, repeat.errors, repeat.skipped),
        (0, 0, 2)
    );
}

#[cfg(unix)]
#[tokio::test]
async fn deleting_a_multi_format_book_is_restartable_and_preserves_shared_covers() {
    use std::os::unix::fs::PermissionsExt;
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, _) = scan_one_epub(root.path(), &files[0]).await;
    let first = root.path().join("sample.epub");
    let protected = root.path().join("protected");
    let second = add_second_format(&app, &protected).await;
    let covers = app.state.paths.config_dir.join("artwork/covers");
    std::fs::create_dir_all(&covers).unwrap();
    let cover = covers.join("shared.jpg");
    std::fs::write(&cover, b"shared artwork").unwrap();
    sqlx::query("UPDATE books SET cover_path=? WHERE id=1")
        .bind(cover.to_str().unwrap())
        .execute(&app.state.db)
        .await
        .unwrap();
    sqlx::raw_sql(
        "INSERT INTO books(title,normalized_title,cover_path)
        SELECT 'Neighbour','neighbour',cover_path FROM books WHERE id=1;
        INSERT INTO deliveries (book_id,file_id,user_id,address,status)
        VALUES(1,2,1,'reader@example.test','PENDING');",
    )
    .execute(&app.state.db)
    .await
    .unwrap();
    let endpoint = "/api/admin/books/1";
    assert_eq!(
        send(&app, "DELETE", endpoint, &cookie, None).await.status(),
        StatusCode::CONFLICT
    );
    assert!(first.is_file() && second.is_file());
    sqlx::query("UPDATE deliveries SET status='FAILED'")
        .execute(&app.state.db)
        .await
        .unwrap();
    let permissions = protected.metadata().unwrap().permissions();
    std::fs::set_permissions(&protected, std::fs::Permissions::from_mode(0o555)).unwrap();
    let response = send(&app, "DELETE", endpoint, &cookie, None).await;
    std::fs::set_permissions(&protected, permissions).unwrap();
    assert!(!first.exists());
    // A privileged process can unlink from a read-only directory.
    if second.exists() {
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let pending: (i64, i64) = sqlx::query_as(
            "SELECT count(*), (SELECT count(*) FROM available_book_files)
             FROM book_files WHERE delete_scope='book'",
        )
        .fetch_one(&app.state.db)
        .await
        .unwrap();
        assert_eq!(pending, (2, 0));
        let config = app.state.paths.config_dir.clone();
        app.state.db.close().await;
        let restarted =
            common::test_app_from_existing_config(config, root.path().to_path_buf()).await;
        let login = common::login(&restarted, "reader", "password123").await;
        let scan = bokhylle_server::library::index_library(&restarted.state)
            .await
            .unwrap();
        assert_eq!(scan.indexed, 0);
        assert_eq!(
            send(
                &restarted,
                "DELETE",
                "/api/admin/books/1/files/2",
                &login,
                None
            )
            .await
            .status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            send(&restarted, "DELETE", endpoint, &login, None)
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            bokhylle_server::library::index_library(&restarted.state)
                .await
                .unwrap()
                .files_found,
            0
        );
        assert_eq!(
            get_json(&restarted, "/api/admin/library-health", &login).await["fileIssues"],
            json!([])
        );
    } else {
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    assert!(!second.exists());
    assert!(cover.is_file());
}

#[tokio::test]
async fn whole_book_deletion_never_absorbs_a_new_edition_or_blocks_its_own_retry() {
    let samples = tempfile::tempdir().unwrap();
    let files = bokhylle_library::fixtures::generate_library(samples.path(), 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, cookie, _) = scan_one_epub(root.path(), &files[0]).await;
    sqlx::query("UPDATE book_files SET delete_scope='book'")
        .execute(&app.state.db)
        .await
        .unwrap();

    // Another version of the same title arrived after an interrupted delete.
    let other = root.path().join("other.epub");
    std::fs::copy(&files[0], &other).unwrap();
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&other)
        .unwrap();
    let mut writer = zip::ZipWriter::new_append(file).unwrap();
    writer.set_comment("New edition").unwrap();
    writer.finish().unwrap();
    let new_digest = bokhylle_server::library::hash_file(&other).unwrap();

    let summary = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!((summary.indexed, summary.errors), (0, 1));
    assert!(matches!(
        bokhylle_server::acquisition::create(&app.state.db, 1, Some(1), None, None, false, false)
            .await,
        Err(bokhylle_server::error::AppError::Conflict(_))
    ));
    assert_eq!(
        send(&app, "DELETE", "/api/admin/books/1", &cookie, None)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert!(!root.path().join("sample.epub").exists());
    assert_eq!(
        bokhylle_server::library::hash_file(&other).unwrap(),
        new_digest
    );
    let scan = bokhylle_server::library::index_library(&app.state)
        .await
        .unwrap();
    assert_eq!((scan.indexed, scan.errors), (1, 0));
}
