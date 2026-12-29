"""Package versioned assets before publishing the HTML and service worker."""

import hashlib
import html
import json
import os
import re
import sys
from pathlib import Path
from urllib.parse import urlsplit


def vue_return_path() -> str:
    path = os.environ.get("NODEKEEP_VUE_PATH", "../vue/")
    try:
        address = urlsplit(path)
    except ValueError:
        raise SystemExit("NODEKEEP_VUE_PATH must be a same-origin relative path") from None
    if (
        not address.path
        or path.startswith("/")
        or address.scheme
        or address.netloc
        or ":" in address.path.partition("/")[0]
        or any(ch.isspace() or ord(ch) < 32 or ord(ch) == 127 or ch == "\\" for ch in path)
    ):
        raise SystemExit("NODEKEEP_VUE_PATH must be a same-origin relative path")
    return path


def write_entry(output: Path, name: str, contents: bytes) -> None:
    temp = output / f"{name}.tmp"
    temp.write_bytes(contents)
    temp.replace(output / name)


def check_paths(name: Path, data: bytes) -> None:
    home = os.fsencode(Path.home())
    if (len(home) > 1 and home + b"/" in data) or re.search(
        rb"(?:/Users/|/home/|[A-Za-z]:[\\/]Users[\\/])[^/\\\x00]+[/\\]", data
    ):
        raise SystemExit(f"Local user path in packaged asset: {name}")


def read_u32(data: bytes, pos: int):
    value = 0
    for shift in range(0, 35, 7):
        if pos >= len(data):
            raise ValueError("Truncated WASM length")
        byte = data[pos]
        pos += 1
        if shift == 28 and byte > 15:
            raise ValueError("Invalid WASM length")
        value |= (byte & 127) << shift
        if byte < 128:
            return value, pos
    raise ValueError("Unterminated WASM length")


def sections(data: bytes):
    if data[:8] != b"\0asm\x01\0\0\0":
        raise ValueError("Invalid WASM header")
    pos = 8
    while pos < len(data):
        start = pos
        kind = data[pos]
        length, pos = read_u32(data, pos + 1)
        end = pos + length
        if end > len(data) or kind > 13:
            raise ValueError("Invalid WASM section")
        name = None
        if kind == 0:
            size, offset = read_u32(data, pos)
            if offset + size > end:
                raise ValueError("Invalid WASM custom section name")
            name = data[offset:offset + size].decode("utf-8")
        yield name, data[start:end]
        pos = end


def without_names(data: bytes) -> bytes:
    parts = list(sections(data))
    if sum(name == "name" for name, _ in parts) != 1:
        raise ValueError("Expected exactly one WASM name section")
    expected = [(name, raw) for name, raw in parts if name != "name"]
    stripped = data[:8] + b"".join(raw for _, raw in expected)
    if list(sections(stripped)) != expected:
        raise ValueError("WASM section mismatch")
    return stripped


def verify_entries(output: Path, release: str) -> None:
    entry = (output / "index.html").read_bytes()
    if not re.search(rb'<html\b[^>]*\sdata-release="' + release.encode() + rb'"', entry):
        raise SystemExit("Missing HTML release identifier")
    if (output / "sw.js").read_bytes() != (output / "nodekeep-beta-sw.js").read_bytes():
        raise SystemExit("Service worker aliases differ")


def package(bindings: Path, output: Path) -> None:
    vue_path = vue_return_path()
    web = Path(__file__).resolve().parent / "web"
    files = {
        path.relative_to(base): path
        for base in (bindings, web)
        for path in base.rglob("*")
        if path.is_file()
    }
    entrypoints = (Path("index.html"), Path("sw.js"))
    required = set(entrypoints) | {Path(name) for name in (
        "boot.js", "dashboard.js", "dashboard_bg.wasm", "style.css", "logs.css", "connections.css", "controls.css", "manifest.webmanifest",
        "icons/icon.svg", "icons/favicon.svg", "icons/favicon-dark.svg", "icons/favicon.ico",
        "icons/apple-touch-icon.png", "icons/pwa-192x192.png", "icons/pwa-512x512.png",
        "icons/pwa-maskable-192x192.png", "icons/pwa-maskable-512x512.png",
    )}
    if missing := required - files.keys():
        raise SystemExit("Missing Rust app files: " + ", ".join(sorted(map(str, missing))))
    digest = hashlib.sha256()
    digest.update(b"vue-return-path\0" + vue_path.encode() + b"\0")
    contents = {name: source.read_bytes() for name, source in sorted(files.items())}
    # For local comparison only. A normal build ships no unverified fonts or imports.
    if directory := os.environ.get("NODEKEEP_LOCAL_FONT_DIR"):
        fonts = Path(directory)
        ranges = fonts / "fonts.css"
        binaries = sorted(fonts.glob("*.woff2"))
        if ranges.is_file() and binaries:
            contents[Path("style.css")] = b"@import './fonts/fonts.css';\n" + contents[Path("style.css")]
            for source in [ranges, *binaries]:
                contents[Path("fonts") / source.name] = source.read_bytes()
    earth = Path("lazy/earth.wasm")
    globe = contents[earth]
    check_paths(earth, globe)
    contents[earth] = without_names(globe)
    optional = {path.relative_to("lazy").as_posix(): [len(data), hashlib.sha256(data).hexdigest()]
                for path, data in contents.items() if path.parts[0] == "lazy"}
    boot = Path("boot.js")
    if contents[boot].count(b"'@OPTIONAL@'") != 1:
        raise ValueError("Missing optional asset manifest marker")
    contents[boot] = contents[boot].replace(b"'@OPTIONAL@'", json.dumps(optional, separators=(",", ":")).encode())
    wasm = Path("dashboard_bg.wasm")
    original = contents[wasm]
    check_paths(wasm, original)
    contents[wasm] = without_names(original)
    file_hashes = {name: hashlib.sha256(data) for name, data in contents.items()}
    for name, file_hash in file_hashes.items():
        digest.update(name.as_posix().encode() + b"\0" + file_hash.digest())
    release = digest.hexdigest()[:20]
    symbols = Path(__file__).resolve().parent / "target" / "symbols" / release
    if output.resolve() in (symbols, *symbols.parents):
        raise ValueError("Symbols must stay outside the package")
    symbols.mkdir(parents=True, exist_ok=True)
    saved = symbols / wasm
    if saved.exists() and saved.read_bytes() != original:
        raise ValueError("Conflicting symbols for this release")
    saved.write_bytes(original)
    saved = symbols / earth.name
    if saved.exists() and saved.read_bytes() != globe:
        raise ValueError("Conflicting globe symbols for this release")
    saved.write_bytes(globe)
    assets = output / "assets" / release
    assets.mkdir(parents=True, exist_ok=True)
    checksums = {}
    for name, data in contents.items():
        if name in entrypoints:
            continue
        check_paths(name, data)
        target = assets / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        # Font binaries are optional. Keep the small range map available offline.
        if name.parts[0] == "lazy":
            continue
        if name.parent == Path("fonts") and name.suffix == ".woff2":
            continue
        checksums["./" + target.relative_to(output).as_posix()] = file_hashes[name].hexdigest()

    index = contents[Path("index.html")].decode().replace("@RELEASE@", release)
    index = index.replace("@VUE_PATH@", html.escape(vue_path, quote=True)).encode()
    checksums["./index.html"] = hashlib.sha256(index).hexdigest()
    worker = contents[Path("sw.js")].decode().replace("@RELEASE@", release)
    if worker.count("'@OPTIONAL@'") != 1:
        raise SystemExit("Missing worker optional asset manifest")
    worker = worker.replace("'@OPTIONAL@'", json.dumps(optional, separators=(",", ":")))
    placeholder = "'@CHECKSUMS@'"
    if worker.count(placeholder) != 1:
        raise SystemExit("Expected one quoted checksum placeholder in sw.js")
    worker = worker.replace(placeholder, json.dumps(checksums, separators=(",", ":")))
    check_paths(Path("index.html"), index)
    check_paths(Path("sw.js"), worker.encode())
    write_entry(output, "index.html", index)
    write_entry(output, "sw.js", worker.encode())
    write_entry(output, "nodekeep-beta-sw.js", worker.encode())
    verify_entries(output, release)
    print(f"{release} · {output}")


if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]))
