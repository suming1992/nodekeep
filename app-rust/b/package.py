"""Package versioned assets before publishing the HTML and service worker."""

import hashlib
import html
import json
import os
import shutil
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


def package(bindings: Path, output: Path) -> None:
    vue_path = vue_return_path()
    web = Path(__file__).resolve().parent / "web"
    templates = sorted(web.iterdir())
    generated = sorted(path for path in bindings.rglob("*") if path.is_file())
    digest = hashlib.sha256()
    digest.update(b"vue-return-path\0" + vue_path.encode() + b"\0")
    for source in templates + generated:
        relative = source.relative_to(web if source in templates else bindings)
        digest.update(str(relative).encode() + b"\0" + hashlib.sha256(source.read_bytes()).digest())
    release = digest.hexdigest()[:20]
    assets = output / "assets" / release
    assets.mkdir(parents=True, exist_ok=True)
    immutable = []
    for source in generated + [web / "boot.js", web / "style.css"]:
        name = source.relative_to(web if source.parent == web else bindings)
        target = assets / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        immutable.append("./" + target.relative_to(output).as_posix())
    for name in ("index.html", "sw.js"):
        text = (web / name).read_text().replace("@RELEASE@", release).replace("@ASSETS@", json.dumps(immutable))
        if name == "index.html":
            text = text.replace("@VUE_PATH@", html.escape(vue_path, quote=True))
        temp = output / (name + ".tmp")
        temp.write_text(text)
        temp.replace(output / name)
    print(f"{release} · {output}")


if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]))
