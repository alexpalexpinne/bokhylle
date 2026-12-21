"""Protect the household state carried from 0.5.1 through migrations 13–15."""

from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).resolve().parents[2] / "migrations"


def migrate(db, start, end):
    for version in range(start, end + 1):
        path, = MIGRATIONS.glob(f"{version:04}_*.sql")
        db.executescript(path.read_text(encoding="utf-8"))


class LibraryUpgrade(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        migrate(self.db, 1, 12)
        self.db.executescript("""
            INSERT INTO users (id, username, password_hash, role, profile_type) VALUES
              (1, 'reader', '', 'admin', 'adult'),
              (2, 'child', '', 'user', 'child');
            INSERT INTO books (id, title, normalized_title) VALUES (7, 'Tides', 'tides');
            INSERT INTO editions (id, book_id, title) VALUES (5, 7, 'Tides');
            INSERT INTO book_files (id, edition_id, path, format, size, sha256) VALUES
              (9, 5, '/library/tides.epub', 'epub', 123, 'first'),
              (10, 5, '/library/tides.pdf', 'pdf', 456, 'second');
        """)

    def upgrade(self):
        migrate(self.db, 13, 15)
        self.db.execute("PRAGMA foreign_keys=ON")
        self.assertEqual(self.db.execute("PRAGMA foreign_key_check").fetchall(), [])

    def test_files_shelves_positions_and_delivery_retries_keep_the_selected_copy(self):
        self.db.executescript("""
            INSERT INTO user_books (user_id, book_id) VALUES (2, 7);
            INSERT INTO browser_reading_positions
                (user_id, book_file_id, sha256, format, locator, percentage, revision)
              VALUES (2, 10, 'second', 'pdf', '3', 0.5, 4);
            INSERT INTO deliveries (id, book_id, file_id, user_id, address, status) VALUES
              (1, 7, 9, 1, 'reader@example.test', 'FAILED'),
              (2, 7, 10, 1, 'reader@example.test', 'PENDING'),
              (3, 7, 10, 1, 'reader@example.test', 'SENT');
        """)
        self.upgrade()
        self.assertEqual(self.db.execute("""
            SELECT f.id, p.locator, p.revision FROM available_book_files f
            JOIN editions e ON e.id = f.edition_id
            JOIN user_books ub ON ub.book_id = e.book_id AND ub.on_shelf = 1
            LEFT JOIN browser_reading_positions p
              ON p.book_file_id = f.id AND p.user_id = ub.user_id AND p.sha256 = f.sha256
            WHERE ub.user_id = 2 ORDER BY f.id
        """).fetchall(), [(9, None, None), (10, '3', 4)])
        self.db.execute("UPDATE book_files SET sha256 = 'changed' WHERE id = 10")
        self.assertEqual(self.db.execute("""
            SELECT status, file_sha256 FROM deliveries ORDER BY id
        """).fetchall(), [('FAILED', 'first'), ('PENDING', 'second'), ('SENT', None)])

    def test_prior_decisions_only_resolve_the_matching_demo_visitors_alert(self):
        for i, status in enumerate(('approved', 'declined', 'requested'), 1):
            adult = i * 2 + 1
            child = adult + 1
            suffix = f"{i:032x}"
            self.db.executemany("""
                INSERT INTO users (id, username, password_hash, role, profile_type)
                VALUES (?, ?, '', 'user', ?)
            """, [(adult, f"demo_adult_{suffix}", 'adult'),
                  (child, f"demo_child_{suffix}", 'child')])
            self.db.execute("""
                INSERT INTO book_requests (id, user_id, book_id, status) VALUES (?, ?, 7, ?)
            """, (i, child, status))
            self.db.execute("""
                INSERT INTO notifications (user_id, book_id, kind, title, body)
                VALUES (?, 7, 'request', 'Child reader requested a book',
                    'Open notifications to approve or decline the sample request.')
            """, (adult,))
        self.db.executescript("""
            INSERT INTO book_requests (user_id, book_id, status) VALUES (2, 7, 'approved');
            INSERT INTO notifications (user_id, book_id, kind, title, body, read)
              VALUES (1, 7, 'request', 'Requested', 'Open Requests to approve or decline.', 0),
                     (1, 7, 'request', 'Requested', 'Open Requests to approve or decline.', 1);
        """)
        self.upgrade()
        self.assertEqual(self.db.execute("""
            SELECT request_id, read, body FROM notifications ORDER BY id
        """).fetchall(), [
            (1, 1, None), (2, 1, None),
            (3, 0, 'Open notifications to approve or decline the sample request.'),
            (None, 0, 'Open Requests for the current status.'),
            (None, 1, 'Open Requests for the current status.'),
        ])
        self.db.execute("DELETE FROM book_requests WHERE id = 2")
        self.assertEqual(self.db.execute("SELECT count(*) FROM notifications").fetchone(), (4,))


if __name__ == "__main__":
    unittest.main()
