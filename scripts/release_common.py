"""Shared release policy. Standard library only; Python 3.11+."""

import re
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ("identicons", "identicons-cli")
VERSION = re.compile(
    r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
    r"(?:-(alpha|beta|rc)\.([1-9][0-9]*))?"
)


def version_key(version):
    match = VERSION.fullmatch(version)
    if not match:
        raise ValueError(f"unsupported release version: {version!r}")
    major, minor, patch, stage, number = match.groups()
    if any(int(n) > 2**64 - 1 for n in (major, minor, patch, number or "0")):
        raise ValueError("release version component exceeds supported range")
    return (
        int(major), int(minor), int(patch),
        {"alpha": 0, "beta": 1, "rc": 2, None: 3}[stage],
        int(number or 0),
    )


def manifest(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def git(*args, root=ROOT):
    return subprocess.check_output(
        ["git", *args], cwd=root, text=True
    ).strip()


def require_clean(root=ROOT):
    if git("status", "--porcelain", "--untracked-files=all", root=root):
        raise ValueError("release preparation requires a clean working tree")


def release_notes(version, root=ROOT):
    text = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    headings = list(re.finditer(r"^## (.+)$", text, re.MULTILINE))
    matches = [i for i, h in enumerate(headings) if h[1] == version]
    if len(matches) != 1:
        raise ValueError("expected exactly one changelog heading for the version")
    i = matches[0]
    end = headings[i + 1].start() if i + 1 < len(headings) else len(text)
    notes = text[headings[i].end():end].strip()
    if not notes:
        raise ValueError("release notes are empty")
    return notes + "\n"


def check_version(root=ROOT, tag=None):
    library = manifest(root / "Cargo.toml")
    cli = manifest(root / "cli/Cargo.toml")
    fuzz = manifest(root / "fuzz/Cargo.toml")
    version = library["package"]["version"]
    version_key(version)
    if cli["package"]["version"] != version:
        raise ValueError("library and CLI versions differ")
    for package in (cli, fuzz):
        if package["dependencies"]["identicons"]["version"] != "=" + version:
            raise ValueError("CLI and fuzz must require the exact library version")
    for path, names in (
        (root / "Cargo.lock", PACKAGES),
        (root / "fuzz/Cargo.lock", ("identicons",)),
    ):
        for name in names:
            local = [
                p for p in manifest(path)["package"]
                if p["name"] == name and "source" not in p
            ]
            if len(local) != 1 or local[0]["version"] != version:
                raise ValueError(f"{path.name}: wrong local version for {name}")
    release_notes(version, root)
    if tag is not None and tag != "v" + version:
        raise ValueError("tag must match both manifests exactly")
    return version
