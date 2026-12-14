"""Check both Cargo archives after packaging the workspace (Python 3.11+)."""

import hashlib
import re
import tarfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def manifest(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def check_package(source, required):
    package = manifest(source / "Cargo.toml")["package"]
    name, version = package["name"], package["version"]
    prefix = f"{name}-{version}"
    path = ROOT / "target" / "package" / f"{prefix}.crate"
    with tarfile.open(path, "r:gz") as archive:
        for member in archive:
            parts = member.name.split("/")[1:]
            if parts[:1] == ["scripts"] or "__pycache__" in parts or member.name.endswith(".pyc"):
                raise SystemExit(f"{path.name}: unexpected maintainer file {member.name}")

        def read(relative):
            member = archive.getmember(f"{prefix}/{relative}")
            if not member.isfile():
                raise SystemExit(f"{path.name}: {relative} is not a regular file")
            stream = archive.extractfile(member)
            if stream is None:
                raise SystemExit(f"{path.name}: cannot read {relative}")
            return stream.read()

        packaged = tomllib.loads(read("Cargo.toml").decode("utf-8"))
        for field in ("name", "version", "rust-version", "license"):
            if packaged["package"][field] != package[field]:
                raise SystemExit(f"{path.name}: unexpected {field}")
        if package["license"] != "MIT OR Apache-2.0":
            raise SystemExit(f"{path.name}: unexpected license expression")
        for relative in ("LICENSE-MIT", "LICENSE-APACHE", "LICENSE", "README.md"):
            if read(relative) != (source / relative).read_bytes():
                raise SystemExit(f"{path.name}: {relative} differs from source")
        for relative in required:
            read(relative)
        if name == "identicons-cli":
            dependency = packaged["dependencies"]["identicons"]
            if "path" in dependency:
                raise SystemExit("CLI archive contains a workspace path dependency")
            if dependency["version"] != "=" + manifest(ROOT / "Cargo.toml")["package"]["version"]:
                raise SystemExit("CLI archive does not require the intended library version")
        print(f"{path.name}: sha256 {hashlib.sha256(path.read_bytes()).hexdigest()}")
    return version


def main():
    library = check_package(
        ROOT, ("src/lib.rs", "docs/formats.md", "docs/images/alice.png", "docs/images/bob.png")
    )
    cli = check_package(ROOT / "cli", ("src/main.rs",))
    if library != cli:
        raise SystemExit("Joint release requires matching library and CLI versions")
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    if not re.search(rf"^## {re.escape(library)}(?:\s|$)", changelog, re.MULTILINE):
        raise SystemExit("Missing changelog entry for the release version")


if __name__ == "__main__":
    main()
