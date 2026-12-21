-- Preserve the original identity, including positions, while an administrator
-- decides what to do with different bytes found at the same path.
ALTER TABLE book_files ADD COLUMN scan_stamp TEXT;
ALTER TABLE book_files ADD COLUMN replacement_sha256 TEXT;
ALTER TABLE book_files ADD COLUMN replacement_title TEXT;

-- The original file rows are also the deletion journal. They hold the exact
-- path, digest and owner until every unlink in the requested scope succeeds.
ALTER TABLE book_files ADD COLUMN delete_scope TEXT CHECK (delete_scope IN ('file', 'book'));
CREATE VIEW available_book_files AS
SELECT * FROM book_files WHERE replacement_sha256 IS NULL AND delete_scope IS NULL;

-- The association, status, event, notices and removal of the placement
-- journal commit together. A separate marker tracks post-commit work.
ALTER TABLE acquisitions ADD COLUMN ready_file_id INTEGER REFERENCES book_files(id) ON DELETE SET NULL;
ALTER TABLE acquisitions ADD COLUMN ready_sha256 TEXT;
ALTER TABLE acquisitions ADD COLUMN completion_pending INTEGER NOT NULL DEFAULT 0;
CREATE INDEX acquisitions_completion_idx ON acquisitions (completion_pending)
WHERE completion_pending = 1;
CREATE INDEX pending_imports_target_idx ON pending_imports (target_path);
