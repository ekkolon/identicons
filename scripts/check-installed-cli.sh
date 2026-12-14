#!/usr/bin/env bash
# Install and exercise the CLI from the packaged sources, outside the workspace.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
version="$(python3 - "$root/Cargo.toml" <<'PY'
import sys
import tomllib
from pathlib import Path

print(tomllib.loads(Path(sys.argv[1]).read_text())["package"]["version"])
PY
)"
for package in identicons identicons-cli; do
    tar -xzf "$root/target/package/$package-$version.crate" -C "$work"
done

# Before publication the registry cannot provide the candidate library.
# Patch only that dependency to the independently extracted package.
# The resulting resolution differs from the registry lockfile, so this
# installation deliberately does not use --locked.
(
    cd "$work"
    cargo install --path "$work/identicons-cli-$version" \
        --root "$work/install" \
        --target-dir "$work/build" \
        --config "patch.crates-io.identicons.path = '$work/identicons-$version'"
)
binary="$work/install/bin/identicon"
test "$("$binary" --version)" = "identicon $version"
python3 "$root/scripts/check-cli-docs.py" "$binary"
