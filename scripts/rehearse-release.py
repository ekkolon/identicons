"""Read-only rehearsal against a previously published signed release."""

import argparse
import importlib.util
import tempfile
from pathlib import Path

from release_artifacts import (
    PACKAGES, TOOLCHAIN, command, digest, filename, package_path, publication_plan,
)
from release_common import ROOT, check_version, version_key


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("worktree", type=Path)
    args = parser.parse_args()
    if not args.tag.startswith("v"):
        parser.error("release tag must start with v")
    version = args.tag[1:]
    version_key(version)
    spec = importlib.util.spec_from_file_location(
        "verify_release_tag", ROOT / "scripts" / "verify-release-tag.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    command("git", "worktree", "add", "--detach", str(args.worktree), "refs/tags/" + args.tag)
    try:
        check_version(args.worktree, args.tag)
        with tempfile.TemporaryDirectory() as work:
            key = Path(work) / "signers.gpg"
            command(
                "curl", "--fail", "--silent", "--show-error", "--location",
                "--proto", "=https", "--max-time", "30", "--retry", "3",
                "https://github.com/ekkolon.gpg", "-o", str(key),
            )
            module.verify(args.tag, key, args.worktree)
        checksums = {}
        # Separate package commands exercise the recovery path after the
        # exact library dependency is already present in the registry.
        for package in PACKAGES:
            command(
                "cargo", "+" + TOOLCHAIN, "package", "-p", package,
                "--locked", "--all-features", "--registry", "crates-io",
                root=args.worktree,
            )
            path = package_path(package, version, args.worktree)
            checksums[filename(package, version)] = digest(path.read_bytes())
            print(f"{path.name}: {checksums[path.name]}", flush=True)
        if publication_plan({"version": version, "sha256": checksums}):
            raise ValueError("published reference is missing packages")
        print("Signed tag and both individually repackaged registry archives verified")
    finally:
        # Cargo's target directory is ignored in the detached worktree.
        command("git", "worktree", "remove", "--force", str(args.worktree))


if __name__ == "__main__":
    main()
