-- A reviewed revision may keep its book_files.id. A retry still belongs to
-- the bytes that were selected when the original delivery was prepared.
ALTER TABLE deliveries ADD COLUMN file_sha256 TEXT;
UPDATE deliveries
SET file_sha256 = (SELECT sha256 FROM book_files WHERE id = deliveries.file_id)
WHERE status IN ('PENDING', 'FAILED');
