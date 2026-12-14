"""Read-only rehearsal against a previously published signed release."""

import argparse
import importlib.util
import tempfile
from pathlib import Path

from release_artifacts import (
    PACKAGES, TOOLCHAIN, command, digest, filename, package_path, publication_plan,
)
from release_common import ROOT, check_version, version_key


def rehearse_preparation(worktree):
    """Prepare a regular release in a disposable tree and test its archives."""
    current = check_version()
    major, minor, patch, stage, _ = version_key(current)
    version = f"{major}.{minor}.{patch if stage < 3 else patch + 1}"
    command("git", "worktree", "add", "--detach", str(worktree), "HEAD")
    try:
        command("python3", "scripts/prepare-release.py", version, root=worktree)
        check_version(worktree, "v" + version)
        command("git", "diff", "--check", root=worktree)
        for manifest in ("Cargo.toml", "fuzz/Cargo.toml"):
            command("cargo", "+" + TOOLCHAIN, "metadata", "--locked",
                    "--format-version", "1", "--manifest-path", manifest,
                    root=worktree)
        command("cargo", "+" + TOOLCHAIN, "package", "--workspace",
                "--locked", "--all-features", "--allow-dirty", "--registry",
                "crates-io", root=worktree)
        command("python3", "scripts/check-packages.py", root=worktree)
        before = {p: digest(package_path(p, version, worktree).read_bytes())
                  for p in PACKAGES}
        command("cargo", "+" + TOOLCHAIN, "publish", "--workspace",
                "--locked", "--all-features", "--allow-dirty", "--dry-run",
                "--no-verify", "--registry", "crates-io", root=worktree)
        if any(digest(package_path(p, version, worktree).read_bytes()) != before[p]
               for p in PACKAGES):
            raise ValueError("regular release dry run changed qualified bytes")
        print(f"Regular release {version} prepared and dry-run verified; no upload")
    finally:
        command("git", "worktree", "remove", "--force", str(worktree))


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
    rehearse_preparation(args.worktree.with_name(args.worktree.name + "-regular"))


if __name__ == "__main__":
    main()
