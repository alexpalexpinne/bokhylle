"""Exercise demo preparation without a network, real books, or visitor data."""

import hashlib
from email.message import Message
import importlib.util
import io
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock
import zipfile

SOURCE = Path(__file__).resolve().parents[2] / "demo"
SPEC = importlib.util.spec_from_file_location("prepare", SOURCE / "prepare.py")
prepare = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(prepare)
URL = "https://standardebooks.org/ebooks/sample/lantern/downloads/sample_lantern.epub?source=download"


def epub(title):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as archive:
        archive.writestr("mimetype", "application/epub+zip")
        archive.writestr("META-INF/container.xml", "<container/>")
        archive.writestr("book.txt", title)
    return stream.getvalue()


def response(data, mime="application/epub+zip"):
    stream = io.BytesIO(data)
    stream.headers = Message()
    stream.headers["Content-Type"] = mime
    return stream


class DemoPreparation(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.base = Path(root.name)
        self.command = [sys.executable, str(shutil.copy(SOURCE / "prepare.py", self.base))]
        self.data = self.base / "data"
        self.samples = {f"sample-{i}": epub(f"The Lantern {i}") for i in range(26)}
        manifest = "".join(
            f"{name}\t{URL}\t{hashlib.sha256(data).hexdigest()}\n"
            for name, data in self.samples.items()
        ).encode()
        self.books = self.base / "books.tsv"
        self.books.write_bytes(manifest)
        self.cache = self.data / "cache" / hashlib.sha256(manifest).hexdigest()
        self.cache.mkdir(parents=True)
        for name, data in self.samples.items():
            (self.cache / f"{name}.epub").write_bytes(data)

    def run_cli(self, *args, success=True):
        result = subprocess.run(self.command + ["--offline", *args], capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        return result.stdout if success else result.stderr

    def test_real_manifest_is_valid_and_has_26_distinct_samples(self):
        books = prepare.manifest((SOURCE / "books.tsv").read_bytes())
        self.assertEqual(len(books), 26)
        self.assertEqual(len({digest for _, digest in books.values()}), 26)

    def test_cache_prepare_verify_reset_verify(self):
        self.run_cli("--current")
        library = self.data / "library"
        self.assertEqual({path.stem: path.read_bytes() for path in library.iterdir()}, self.samples)
        state = self.data / "config" / "visitor"
        state.touch()
        before = {path: path.stat().st_mtime_ns for path in self.data.rglob("*")}
        self.run_cli("--verify")
        self.assertEqual(before, {path: path.stat().st_mtime_ns for path in self.data.rglob("*")})
        self.run_cli("--reset")
        self.assertFalse(state.exists())
        self.run_cli("--verify", "--current")
        self.assertEqual(len(list(self.cache.iterdir())), 26)

    def test_only_prepare_recovers_interrupted_sample_writes(self):
        self.run_cli()
        library = self.data / "library"
        previous = library / "sample-1.epub.part"
        staged = library / ".bokhylle-sample-2.epub.e5k9u6bb.part"
        unexpected = library / "something-else.epub.part"
        previous.touch()
        staged.touch()
        unexpected.touch()
        self.assertIn("unexpected file", self.run_cli(success=False))
        self.assertTrue(previous.exists() and staged.exists() and unexpected.exists())
        unexpected.unlink()
        for flag in ("--verify", "--reset"):
            self.assertIn("unexpected file", self.run_cli(flag, success=False))
            self.assertTrue(previous.exists() and staged.exists())
        (library / "sample-2.epub").unlink()
        self.run_cli()
        self.assertFalse(previous.exists() or staged.exists())
        self.run_cli("--verify", "--current")

    def test_changed_manifest_never_reuses_wrong_cache(self):
        self.books.write_bytes(self.books.read_bytes() + b"# new manifest\n")
        self.assertIn("sample-0: verified cache entry is missing", self.run_cli(success=False))
        self.assertFalse((self.data / "config" / ".bokhylle-demo").exists())

    def test_reset_refuses_mixed_library_before_touching_state(self):
        self.run_cli()
        state = self.data / "config" / "visitor"
        state.touch()
        (self.data / "library" / "sample-9.epub").write_bytes(epub("Another edition"))
        self.assertIn("sample-9: SHA-256 mismatch", self.run_cli("--reset", success=False))
        self.assertTrue(state.exists())

    def test_failing_sample_and_failure_kind_are_identified(self):
        path = self.cache / "sample-0.epub"
        for data, reason in [(b"<html/>", "HTML"), (b"unrelated", "ZIP file"),
                             (epub("Unpinned"), "SHA-256"), (b"x" * (prepare.MAX_EPUB_BYTES + 1), "exceeds")]:
            with self.subTest(reason=reason):
                path.write_bytes(data)
                self.assertRegex(self.run_cli(success=False), f"sample-0: .*{reason}")
                self.assertFalse((self.data / "library" / path.name).exists())

    def test_symlinked_cache_and_marker_are_refused(self):
        (self.cache / "sample-0.epub").unlink()
        (self.cache / "sample-0.epub").symlink_to(self.cache / "sample-1.epub")
        self.assertIn("regular file", self.run_cli(success=False))
        marker = self.data / "config" / ".bokhylle-demo"
        marker.symlink_to(self.books)
        self.assertIn("symlinked", self.run_cli("--reset", success=False))

    def test_only_one_same_path_download_instruction_is_followed(self):
        target = URL.split("?")[0] + "?download-token=sample.123"
        for link in [target, target.replace("sample_lantern", "other"), "https://example.com/book", target + "&more=1"]:
            page = f'<meta http-equiv="refresh" content="0; url={link}" />'.encode()
            opener = Mock()
            book = self.samples["sample-1"]
            opener.open.side_effect = [response(page, "application/xhtml+xml"), response(book)]
            if link == target:
                self.assertEqual(prepare.fetch(URL, opener), book)
                self.assertEqual(opener.open.call_args.args[0].full_url, target)
            else:
                with self.assertRaisesRegex(ValueError, "HTML"):
                    prepare.fetch(URL, opener)
                self.assertEqual(opener.open.call_count, 1)
        opener.open.side_effect = [response(page, "text/html"), response(page, "text/html")]
        with self.assertRaisesRegex(ValueError, "HTML"):
            prepare.fetch(URL, opener)
