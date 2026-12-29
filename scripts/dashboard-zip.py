"""Write a platform-independent ZIP, including only the checked dist files."""
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_STORED

# Avoid host zlib versions, local times, directory order, umask and extra fields.
with ZipFile("nodekeep-dist.zip", "x") as archive:
    for path in sorted(Path("dist").rglob("*")):
        if path.is_symlink():
            raise ValueError(f"Unexpected symlink {path}")
        if path.is_file():
            entry = ZipInfo(path.as_posix(), (1980, 1, 1, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, path.read_bytes(), compress_type=ZIP_STORED)
