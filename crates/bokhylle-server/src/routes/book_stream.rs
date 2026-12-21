//! Serve the already verified handle. Reopening its path after the identity
//! check could read a replacement file. All three routes support a single
//! byte range (used by PDF readers) and keep responses out of shared caches.
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use bokhylle_core::BookFormat;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::{error::AppError, services::reader::ReadableFile};

pub(super) async fn serve(
    file: ReadableFile,
    request: Request,
    disposition: HeaderValue,
) -> Result<Response, AppError> {
    let mut stream = tokio::fs::File::from_std(file.handle);
    let size = file.size;
    let mut response = Response::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, no-store")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(
            header::CONTENT_TYPE,
            match file.format {
                BookFormat::Epub => "application/epub+zip",
                BookFormat::Pdf => "application/pdf",
                BookFormat::Cbz => "application/vnd.comicbook+zip",
            },
        );

    let mut length = size;
    // Without a matching validator an If-Range request requires the full body.
    if !request.headers().contains_key(header::IF_RANGE)
        && let Some(range) = request.headers().get(header::RANGE)
    {
        let range = range
            .to_str()
            .ok()
            .and_then(|value| http_range_header::parse_range_header(value).ok())
            .filter(|parsed| parsed.ranges.len() == 1)
            .and_then(|parsed| parsed.validate(size).ok())
            .and_then(|mut ranges| ranges.pop());
        let Some(range) = range else {
            return Ok(response
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                .body(Body::empty())
                .expect("valid range response"));
        };
        let (start, end) = range.into_inner();
        length = end - start + 1;
        stream.seek(std::io::SeekFrom::Start(start)).await?;
        response = response
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
    }
    let body = if request.method() == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(ReaderStream::with_capacity(stream.take(length), 64 * 1024))
    };
    Ok(response
        .header(header::CONTENT_LENGTH, length)
        .body(body)
        .expect("valid book response"))
}
