#!/usr/bin/env python3
"""Prepare isolated, checksum-verified public-domain books for the demo."""

import argparse
import hashlib
import io
import os
from pathlib import Path
import re
import shutil
import tempfile
import urllib.error
import urllib.parse
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
CONFIG = DATA / "config"
LIBRARY = DATA / "library"
MARKER = CONFIG / ".bokhylle-demo"
MARKER_TEXT = "bokhylle-demo-v1\n"
MAX_EPUB_BYTES = 20 * 1024 * 1024
# SHA-256 over the complete, sorted list of "<sha256>  <name>.epub\n" records
# from books.tsv at 70f4288, ead28ad and d312f2a. These sets can still be reset
# in place. Never mix editions or use a previous pin for a new download.
PREVIOUS = {
    "4672f182fae6b8f04ccf6d1117dff12358ae132d2035e9d6e8be3848163b908a": "2026-09-30",
    "a28b6fcaf18d9915abd3ccb10d7a78cd1b9b1d277d06e820c88ebdee984f9fcf": "2026-10-23",
    "59069b83c0fc388dc1bf69ffc654fcdd6ca3ae6efef37a08712b76722d9483c0": "2026-11-22",
}


def manifest(raw: bytes) -> dict[str, tuple[str, str]]:
    books = {}
    for line in raw.decode().splitlines():
        if not line or line.startswith("#"):
            continue
        name, url, digest = line.split("\t")
        if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", name):
            raise ValueError(f"invalid sample book name: {name}")
        if name in books:
            raise ValueError(f"duplicate sample book: {name}")
        if not re.fullmatch(r"[a-f0-9]{64}", digest):
            raise ValueError(f"invalid checksum for {name}")
        if not re.fullmatch(r"https://standardebooks\.org/ebooks/(?:[a-z0-9-]+/)+downloads/[a-z0-9_-]+\.epub\?source=download", url):
            raise ValueError(f"{name}: unexpected ebook source")
        books[name] = (url, digest)
    if not books:
        raise ValueError("empty sample manifest")
    return books


def read_limited(stream) -> bytes:
    data = stream.read(MAX_EPUB_BYTES + 1)
    if len(data) > MAX_EPUB_BYTES:
        raise ValueError(f"sample exceeds {MAX_EPUB_BYTES} bytes")
    if data.lstrip().startswith(b"<"):
        raise ValueError("received HTML or XML instead of an EPUB")
    if not data.startswith(b"PK\x03\x04"):
        raise ValueError("expected an EPUB ZIP file")
    return data


def verified(data: bytes, expected: str) -> None:
    # Authenticate bytes before parsing any archive entries.
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError("SHA-256 mismatch with the pinned edition")
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            mime = b"application/epub+zip"
            if archive.getinfo("mimetype").file_size != len(mime) or archive.read("mimetype") != mime:
                raise ValueError("invalid EPUB mimetype")
            archive.getinfo("META-INF/container.xml")
    except (zipfile.BadZipFile, KeyError) as error:
        raise ValueError("invalid EPUB archive or missing container") from error


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch(url: str, opener=None) -> bytes:
    # Standard Ebooks can return an XHTML page with a one-use download link.
    # Follow it once, only on the same HTTPS host and exact same book path.
    opener = opener or urllib.request.build_opener(NoRedirect)
    target = url
    for attempt in range(2):
        request = urllib.request.Request(target, headers={"User-Agent": "Bokhylle-demo-seed/1.0"})
        try:
            with opener.open(request, timeout=30) as response:
                content_type = response.headers.get_content_type()
                if content_type not in ("text/html", "application/xhtml+xml"):
                    return read_limited(response)
                if attempt == 0:
                    page = response.read(64 * 1024)
                    match = re.search(rb'<meta\s+http-equiv="refresh"\s+content="0;\s*url=([^"]+)"', page, re.I)
                    if match:
                        target = urllib.parse.urljoin(url, match[1].decode("ascii"))
                        path = url.partition("?")[0]
                        if re.fullmatch(re.escape(path) + r"\?download-token=[A-Za-z0-9._~-]+", target):
                            continue
                raise ValueError("received HTML instead of an EPUB or an unsupported download link")
        except urllib.error.HTTPError as error:
            raise ValueError(f"download failed with HTTP {error.code}") from None
        except OSError:
            raise ValueError("could not reach Standard Ebooks") from None


def read_file(path: Path) -> bytes:
    if path.is_symlink() or not path.is_file():
        raise ValueError("expected a regular file")
    with path.open("rb") as stream:
        return read_limited(stream)


def write_file(path: Path, data: bytes) -> None:
    with tempfile.NamedTemporaryFile(
        dir=path.parent, prefix=f".bokhylle-{path.name}.", suffix=".part", delete=False
    ) as stream:
        try:
            stream.write(data)
            stream.close()
            os.replace(stream.name, path)
        finally:
            Path(stream.name).unlink(missing_ok=True)


def previous_set(books) -> str | None:
    # Only check complete existing libraries. No network access or writes.
    if not all((LIBRARY / f"{name}.epub").is_file() for name in books):
        return None
    records = hashlib.sha256()
    for name in sorted(books):
        try:
            digest = hashlib.sha256(read_file(LIBRARY / f"{name}.epub")).hexdigest()
        except (ValueError, OSError) as error:
            raise ValueError(f"{name}: {error}") from None
        records.update(f"{digest}  {name}.epub\n".encode())
    return PREVIOUS.get(records.hexdigest())


def prepare(args) -> None:
    raw = (ROOT / "books.tsv").read_bytes()
    books = manifest(raw)
    cache = args.cache_dir / hashlib.sha256(raw).hexdigest()
    if any(path.is_symlink() for path in (DATA, CONFIG, LIBRARY, DATA / "downloads", MARKER)):
        raise ValueError("refusing symlinked demo storage")
    if MARKER.exists() or args.reset or args.verify:
        if not MARKER.is_file() or MARKER.read_text() != MARKER_TEXT:
            raise ValueError("demo marker missing or invalid")
    elif (CONFIG / "bokhylle.db").exists():
        raise ValueError("refusing to mark an existing database as a demo")

    checking = args.verify or args.reset
    if checking:
        if not LIBRARY.is_dir():
            raise ValueError("demo library is missing")
    else:
        for path in (CONFIG, LIBRARY, DATA / "downloads"):
            path.mkdir(parents=True, exist_ok=True)
        if args.cache_dir.is_symlink() or cache.is_symlink():
            raise ValueError("refusing symlinked sample cache")

    expected = {f"{name}.epub" for name in books}
    interrupted = []
    for path in LIBRARY.iterdir():
        # Only a normal preparation may remove interrupted sample writes.
        # Older scripts used the exact <name>.epub.part spelling.
        staged = re.fullmatch(r"\.bokhylle-(.+\.epub)\.[a-z0-9_]+\.part", path.name)
        if not checking and not path.is_symlink() and path.is_file() and (
            (path.suffix == ".part" and path.stem in expected)
            or (staged and staged.group(1) in expected)
        ):
            interrupted.append(path)
        elif path.name not in expected or path.is_symlink() or not path.is_file():
            raise ValueError(f"unexpected file in demo library: {path.name}")
    for path in interrupted:
        path.unlink()

    previous = None if args.current else previous_set(books)
    if previous:
        print(f"Verified the complete previous catalogue from {previous}. New installs use books.tsv.")
    else:
        for name, (url, digest) in books.items():
            destination = LIBRARY / f"{name}.epub"
            cached = cache / destination.name
            try:
                if destination.exists():
                    data = read_file(destination)
                elif checking:
                    raise ValueError("missing sample EPUB")
                elif cached.exists() or cached.is_symlink():
                    data = read_file(cached)
                elif args.offline:
                    raise ValueError("verified cache entry is missing in offline mode")
                else:
                    data = fetch(url)
                verified(data, digest)
                if not checking:
                    if not args.offline and not cached.exists():
                        cache.mkdir(parents=True, exist_ok=True)
                        write_file(cached, data)
                    if not destination.exists():
                        write_file(destination, data)
                        print(f"Installed {name}", flush=True)
            except (ValueError, OSError) as error:
                raise ValueError(f"{name}: {error}") from None

    if args.reset:
        shutil.rmtree(CONFIG)
        CONFIG.mkdir()
    if not args.verify:
        write_file(MARKER, MARKER_TEXT.encode())
    print(f"Demo {'verified' if args.verify else 'prepared'} at {DATA} ({len(books)} samples)")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--reset", action="store_true", help="delete visitor state after stopping the demo")
    mode.add_argument("--verify", action="store_true", help="check the marker and all samples without writing files")
    parser.add_argument("--cache-dir", type=Path, default=DATA / "cache", help="parent of manifest-specific sample caches")
    parser.add_argument("--offline", action="store_true", help="use only existing samples or a verified cache")
    parser.add_argument("--current", action="store_true", help="require the exact current books.tsv, even for an existing demo")
    try:
        prepare(parser.parse_args())
    except (ValueError, OSError) as error:
        raise SystemExit(f"Demo preparation failed: {error}") from None


if __name__ == "__main__":
    main()
