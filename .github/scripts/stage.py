"""Stage only the validated packages belonging to this exact release."""
import hashlib
import json
import re
import shutil
import sys
import tomllib
from pathlib import Path

PACKAGES = {
    "x86_64-unknown-linux-gnu": ["amd64.AppImage", "amd64.deb", "amd64.rpm"],
    "x86_64-pc-windows-msvc": ["x64-setup.exe", "x64.msi"],
    "aarch64-apple-darwin": ["aarch64.dmg"],
    "x86_64-apple-darwin": ["x64.dmg"],
}


def stage(tag, source, output):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError("Expected a stable vX.Y.Z tag")
    version = tag[1:]
    versions = [
        json.loads(Path(path).read_text())["version"]
        for path in ("web/package.json", "src-tauri/tauri.conf.json")
    ]
    versions.extend([
        tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"],
        tomllib.loads(Path("src-tauri/Cargo.toml").read_text())["package"]["version"],
    ])
    if set(versions) != {version}:
        raise ValueError(f"{tag} does not match all package versions {versions}")
    notes = Path(f"docs/releases/{tag}.md").read_text()
    expected = {
        source / f"OpenBud-{target}" / f"OpenBud_{version}_{suffix}"
        for target, suffixes in PACKAGES.items() for suffix in suffixes
    }
    actual = {p for p in source.rglob("*") if p.is_file()}
    if actual != expected:
        raise ValueError(f"Missing {expected - actual}, unexpected {actual - expected}")
    output.mkdir()
    with (output / "SHA256SUMS.txt").open("w") as manifest:
        for path in sorted(expected, key=lambda p: p.name):
            if path.is_symlink() or not path.stat().st_size or path.name not in notes:
                raise ValueError(f"Invalid or undocumented file {path}")
            shutil.copyfile(path, output / path.name)
            with path.open("rb") as file:
                digest = hashlib.file_digest(file, "sha256").hexdigest()
            print(f"{digest}  {path.name}", file=manifest)


if __name__ == "__main__":
    stage(sys.argv[1], Path("artifacts"), Path("dist"))
