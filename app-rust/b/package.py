"""Package versioned assets before publishing the HTML and service worker."""

import hashlib
import zipfile
import json
import os
import re
import sys
from pathlib import Path

BETA_SHA = "7dbb7342e5d3f64c87e0a95413a47b9bb665cfe4432c6479cb600b7a3290918b"
FONT_EXTENSIONS = {".woff", ".woff2", ".ttf", ".otf", ".ttc"}


def beta_fonts() -> dict[Path, bytes]:
    source = os.environ.get("NODEKEEP_FONT_ARCHIVE")
    if not source:
        raise SystemExit("Set NODEKEEP_FONT_ARCHIVE to the local beta.14 dist.zip")
    with open(source, "rb") as handle:
        if hashlib.sha256(handle.read()).hexdigest() != BETA_SHA:
            raise SystemExit("Unexpected beta.14 font archive")
        with zipfile.ZipFile(handle) as archive:
            fonts = {}
            for filename in archive.namelist():
                path = Path(filename)
                if path.parent != Path("dist/assets") or path.name.startswith("PingFangSC"):
                    continue
                if path.suffix in FONT_EXTENSIONS or path.name in {
                    "MiSans-VF-CLK-r3pe.css", "SarasaUiSC-Regular-BpZRJMzz.css", "fira-sans-CYjKTHss.css"
                }:
                    fonts[Path("fonts") / path.name] = archive.read(filename)
            # Preserve the original flag declarations and limit fallback to
            # flag sequences so ordinary Latin text never pulls a flag font.
            rules = re.findall(rb"@font-face\{font-family:(?:NotoEmoji|Twemoji);[^}]+\}",
                               archive.read("dist/assets/index-D0UDUJ36.css"))
            if len(rules) != 2 or len(fonts) != 204:
                raise SystemExit("Incomplete beta.14 fonts")
            fonts[Path("fonts/flags.css")] = b"\n".join(
                rule[:-1] + b";font-display:swap;unicode-range:U+1F1E6-1F1FF"
                + (b",U+1F3F4,U+E0062-E007F" if b"font-family:Twemoji;" in rule else b"")
                + b"}" for rule in rules
            )
            return fonts


def verify_fonts(output: Path, assets: Path, fonts: dict[Path, bytes]) -> None:
    # The allowlist covers the exact sheet bytes, including inline subsets.
    for path in output.rglob("*"):
        if not path.is_file():
            continue
        if "pingfang" in path.name.lower():
            raise SystemExit("Forbidden font file")
        if path.is_relative_to(assets / "fonts"):
            if fonts.get(path.relative_to(assets)) != path.read_bytes():
                raise SystemExit("Unexpected font asset")
        elif path.suffix.lower() in FONT_EXTENSIONS:
            raise SystemExit("Unexpected font outside fonts/")
        elif path.suffix.lower() == ".css" and re.search(
            rb"pingfang|@font-face|data:(?:font|application/(?:x-font|font))", path.read_bytes(), re.I
        ):
            raise SystemExit("Unexpected font in stylesheet")
    for name in fonts:
        if not (assets / name).is_file():
            raise SystemExit("Missing font asset")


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
    if (output / "THIRD_PARTY_NOTICES.txt").read_bytes() != b"\xef\xbb\xbf" + (output / "THIRD_PARTY_NOTICES.md").read_bytes():
        raise SystemExit("Notice text must match Markdown with UTF-8 BOM")
    entry = (output / "index.html").read_bytes()
    if not re.search(rb'<html\b[^>]*\sdata-release="' + release.encode() + rb'"', entry):
        raise SystemExit("Missing HTML release identifier")
    if (output / "sw.js").read_bytes() != (output / "nodekeep-beta-sw.js").read_bytes():
        raise SystemExit("Service worker aliases differ")


def package(bindings: Path, output: Path) -> None:
    if output.exists() and any(output.iterdir()):
        raise SystemExit("Use an empty output directory to avoid stale assets")
    fonts = beta_fonts()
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
    contents = {name: source.read_bytes() for name, source in sorted(files.items())}
    root_files = {
        Path("THIRD_PARTY_NOTICES.md"): contents.pop(Path("THIRD_PARTY_NOTICES.md")),
        Path("LICENSE"): (web.parents[2] / "LICENSE").read_bytes(),
    }
    notice = Path("THIRD_PARTY_NOTICES.md")
    for field in ("repository", "version"):
        root_files[notice] = root_files[notice].replace(f"@{field.upper()}@".encode(), (web.parent / field).read_bytes())
    root_files[Path("THIRD_PARTY_NOTICES.txt")] = root_files[Path("THIRD_PARTY_NOTICES.md")].decode("utf-8").encode("utf-8-sig")
    for filename in ("MiSans-License.pdf", "sing-box-LICENSE.txt"):
        name = Path("licenses") / filename
        root_files[name] = (web.parent / name).read_bytes()
    contents.update(fonts)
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
    for name, data in root_files.items():
        check_paths(name, data)
        dest = output / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    checksums = {}
    for name, data in contents.items():
        if name in entrypoints:
            continue
        check_paths(name, data)
        target = assets / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        # Font stylesheets contain inline subsets and must also stay optional.
        if name.parts[0] == "lazy":
            continue
        if name.parts[0] == "fonts":
            continue
        checksums["./" + target.relative_to(output).as_posix()] = file_hashes[name].hexdigest()

    index = contents[Path("index.html")].decode().replace("@RELEASE@", release)
    index = index.encode()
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
    verify_fonts(output, assets, fonts)
    verify_entries(output, release)
    print(f"{release} · {output}")


if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]))
