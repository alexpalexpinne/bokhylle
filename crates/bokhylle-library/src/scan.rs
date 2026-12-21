use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use bokhylle_core::BookFormat;
use walkdir::WalkDir;

use crate::error::LibraryError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub format: BookFormat,
    pub size: u64,
    pub modified: Option<i64>,
}

pub fn scan(root: &Path) -> Result<Vec<ScannedFile>, LibraryError> {
    // Preserve the original collection helper's empty result for an absent
    // path. The server uses the reporting variant to distinguish an outage.
    match scan_with_errors(root) {
        Err(LibraryError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(Vec::new())
        }
        result => result.map(|(files, _)| files),
    }
}

/// An unreadable root is not an empty library. Report inaccessible subtrees
/// separately so a partial walk cannot prove a file has only one new location.
pub fn scan_with_errors(root: &Path) -> Result<(Vec<ScannedFile>, usize), LibraryError> {
    std::fs::read_dir(root)?;
    let mut files = Vec::new();
    let mut errors = 0;

    let entries = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0 || !is_ignored_dir(&entry.file_name().to_string_lossy())
        });

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if error.depth() == 0 => return Err(std::io::Error::from(error).into()),
            Err(_) => {
                errors += 1;
                continue;
            }
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let name = entry.file_name().to_string_lossy();
        if is_ignored_file(&name) {
            continue;
        }

        let extension = entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        let Some(format) = BookFormat::from_extension(extension) else {
            continue;
        };

        let Ok(metadata) = entry.metadata() else {
            errors += 1;
            continue;
        };
        let size = metadata.len();
        let modified = metadata.modified().ok().and_then(system_time_to_epoch);

        files.push(ScannedFile {
            path: entry.path().to_path_buf(),
            format,
            size,
            modified,
        });
    }

    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok((files, errors))
}

fn is_ignored_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "@eaDir" | "$RECYCLE.BIN" | "System Volume Information" | "lost+found"
        )
}

fn is_ignored_file(name: &str) -> bool {
    name.starts_with('.') || name.starts_with("._") || matches!(name, "Thumbs.db" | "desktop.ini")
}

fn system_time_to_epoch(time: std::time::SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_file(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"content").unwrap();
    }

    #[test]
    fn finds_supported_files_and_skips_junk() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        write_file(&root.join("Andy Weir/Project Hail Mary.epub"));
        write_file(&root.join("Frank Herbert/Dune.PDF"));
        write_file(&root.join("notes.txt"));
        write_file(&root.join("cover.jpg"));
        write_file(&root.join(".DS_Store"));
        write_file(&root.join("Thumbs.db"));
        write_file(&root.join("._hidden.epub"));
        write_file(&root.join("@eaDir/Thumbs.db"));
        write_file(&root.join(".hidden/secret.epub"));

        let files = scan(root).unwrap();

        let paths: Vec<String> = files
            .iter()
            .map(|file| file.path.strip_prefix(root).unwrap().display().to_string())
            .collect();

        assert_eq!(
            paths,
            vec!["Andy Weir/Project Hail Mary.epub", "Frank Herbert/Dune.PDF"]
        );
        assert_eq!(files[0].format, BookFormat::Epub);
        assert_eq!(files[1].format, BookFormat::Pdf);
        assert!(files[0].size > 0);
    }

    #[test]
    fn missing_root_yields_empty_scan() {
        let dir = tempfile::tempdir().unwrap();
        let files = scan(&dir.path().join("does-not-exist")).unwrap();
        assert!(files.is_empty());
        assert!(
            matches!(scan_with_errors(&dir.path().join("does-not-exist")), Err(LibraryError::Io(error)) if error.kind()==std::io::ErrorKind::NotFound)
        );
    }
}
