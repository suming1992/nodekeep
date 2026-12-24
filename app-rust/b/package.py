"""Package versioned assets before publishing the HTML and service worker."""

import hashlib
import json
import shutil
import sys
from pathlib import Path


def package(bindings: Path, output: Path) -> None:
    web = Path(__file__).resolve().parent / "web"
    templates = sorted(web.iterdir())
    generated = sorted(path for path in bindings.rglob("*") if path.is_file())
    digest = hashlib.sha256()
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
        temp = output / (name + ".tmp")
        temp.write_text(text)
        temp.replace(output / name)
    print(f"{release} · {output}")


if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]))
