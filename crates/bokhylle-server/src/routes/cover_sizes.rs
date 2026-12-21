//! Derivatives are disposable server-side artwork. This module runs only
//! after the library route has checked access, even for a warm cache hit.
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use axum::http::header;
use axum::response::{IntoResponse, Response};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use super::image_cache;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PIXELS: u64 = 24_000_000;
static DECODERS: Semaphore = Semaphore::const_new(2);

pub(super) struct Cover<'a> {
    pub config: &'a Path,
    pub width: Option<u32>,
    pub title: &'a str,
    pub authors: &'a [String],
}

fn response(mime: &'static str, bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; sandbox",
            ),
        ],
        bytes,
    )
        .into_response()
}

fn read_bounded(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

enum Source {
    File(PathBuf),
    Download(Vec<u8>),
}

struct Picture {
    mime: &'static str,
    bytes: Vec<u8>,
    save_to: Option<PathBuf>,
}

impl Cover<'_> {
    pub fn placeholder(&self) -> Response {
        response(
            "image/svg+xml",
            bokhylle_library::covers::placeholder_svg(self.title, self.authors),
        )
    }

    pub async fn file(&self, path: &Path, mime: &'static str) -> Option<Response> {
        self.serve(Source::File(path.to_owned()), mime).await
    }

    pub async fn download(&self, bytes: Vec<u8>) -> Response {
        self.serve(Source::Download(bytes), "image/jpeg")
            .await
            .unwrap_or_else(|| self.placeholder())
    }

    async fn serve(&self, source: Source, mime: &'static str) -> Option<Response> {
        let width = self.width;
        let cache = self.config.join("cache/cover-sizes");
        let permit = DECODERS.acquire().await.ok()?;
        // Include source reads and digest work in the bound. Waiting requests
        // should not each hold an original artwork buffer in memory.
        let picture = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let bytes = match source {
                Source::File(path) => read_bounded(&path)?,
                Source::Download(bytes) => bytes,
            };
            if !bokhylle_library::covers::usable_cover(&bytes) || bytes.len() as u64 > MAX_BYTES {
                return None;
            }
            // Preserve the original endpoint, vector art and formats not
            // supported by the bounded raster decoder.
            Some(match width {
                Some(width) if !matches!(mime, "image/svg+xml" | "image/gif" | "image/bmp") => {
                    resized(&cache, bytes, width)
                }
                _ => Some(Picture {
                    mime,
                    bytes,
                    save_to: None,
                }),
            })
        })
        .await
        .ok()??;
        let Some(picture) = picture else {
            return Some(self.placeholder());
        };
        if let Some(path) = picture.save_to
            && let Err(error) = image_cache::write_atomic(&path, &picture.bytes).await
        {
            tracing::warn!(%error, "library.cover.derivative_cache_write_failed");
        }
        Some(response(picture.mime, picture.bytes))
    }
}

fn resized(cache: &Path, bytes: Vec<u8>, width: u32) -> Option<Picture> {
    let hash = hex::encode(Sha256::digest(&bytes));
    let path = cache.join(format!("v1-{width}-{hash}"));
    if let Some(bytes) = read_bounded(&path)
        && let Ok(format @ (ImageFormat::Jpeg | ImageFormat::Png)) = image::guess_format(&bytes)
    {
        return Some(Picture {
            mime: format.to_mime_type(),
            bytes,
            save_to: None,
        });
    }

    let format = image::guess_format(&bytes).ok()?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    ) {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    if image.width() > width || image.height() > width * 3 {
        image = image.thumbnail(width, width * 3);
    }

    let mut output = Cursor::new(Vec::new());
    let mime = if image.color().has_alpha() && image.to_rgba8().pixels().any(|p| p.0[3] < 255) {
        image.write_to(&mut output, ImageFormat::Png).ok()?;
        "image/png"
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, 86)
            .encode_image(&image.to_rgb8())
            .ok()?;
        "image/jpeg"
    };
    Some(Picture {
        mime,
        bytes: output.into_inner(),
        save_to: Some(path),
    })
}
