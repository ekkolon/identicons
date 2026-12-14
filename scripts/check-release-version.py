"""Check joint package versions and the optional exact prerelease tag."""

import argparse
import re
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def manifest(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="Require an exact, numbered prerelease tag")
    args = parser.parse_args()
    library = manifest(ROOT / "Cargo.toml")
    cli = manifest(ROOT / "cli/Cargo.toml")
    fuzz = manifest(ROOT / "fuzz/Cargo.toml")
    version = library["package"]["version"]
    if cli["package"]["version"] != version:
        parser.error("library and CLI versions differ")
    for package in (cli, fuzz):
        if package["dependencies"]["identicons"]["version"] != "=" + version:
            parser.error("the CLI and fuzz workspace must require the exact library version")
    for path, names in (
        (ROOT / "Cargo.lock", ("identicons", "identicons-cli")),
        (ROOT / "fuzz/Cargo.lock", ("identicons",)),
    ):
        for name in names:
            local = [
                p for p in manifest(path)["package"]
                if p["name"] == name and "source" not in p
            ]
            if len(local) != 1 or local[0]["version"] != version:
                parser.error(f"{path.name}: wrong local package version for {name}")
    if not re.search(
        rf"^## {re.escape(version)}$", (ROOT / "CHANGELOG.md").read_text(),
        re.MULTILINE,
    ):
        parser.error("missing exact changelog heading")
    if args.tag is not None:
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta|rc)\.[1-9][0-9]*", version):
            parser.error("automated publication currently accepts numbered prereleases only")
        if args.tag != "v" + version:
            parser.error("tag must match both manifests exactly")
    print(version)


if __name__ == "__main__":
    main()
