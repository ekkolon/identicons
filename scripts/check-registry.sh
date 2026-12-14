#!/usr/bin/env bash
# Read-only post-publication qualification. Run from the released commit.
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

for toolchain in 1.85.0 stable; do
    consumer="$work/consumer-$toolchain"
    mkdir -p "$consumer/src"
    cat > "$consumer/Cargo.toml" <<EOF
[package]
name = "identicons-registry-consumer"
version = "0.0.0"
edition = "2024"
rust-version = "1.85"
publish = false

[dependencies]
identicons = { version = "=$version", default-features = false, features = ["png", "svg"] }
EOF
    cat > "$consumer/src/main.rs" <<'EOF'
use identicons::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    std::fs::write("alice.png", avatar.to_png()?)?;
    println!("{}", avatar.identity());
    Ok(())
}
EOF
    (
        cd "$consumer"
        cargo "+$toolchain" run --quiet > digest.txt
        cargo "+$toolchain" install identicons-cli --version "=$version" \
            --locked --root "$consumer/install"
        binary="$consumer/install/bin/identicon"
        test "$("$binary" --version)" = "identicon $version"
        "$binary" --seed alice -o cli.png
        test -s alice.png
        test -s cli.png
        # Compare digest metadata, not encoder-dependent compressed bytes.
        "$binary" --seed alice --info-json > cli.json
        python3 - digest.txt cli.json <<'PY'
import json
import sys
from pathlib import Path

if json.loads(Path(sys.argv[2]).read_text())["digest"] != Path(sys.argv[1]).read_text().strip():
    raise SystemExit("published CLI and library disagree on the identity")
PY
        python3 "$root/scripts/check-cli-docs.py" "$binary"
        python3 - "$root/tests/conformance-v1.json" digest.txt <<'PY'
import json
import sys
from pathlib import Path

vectors = json.loads(Path(sys.argv[1]).read_text())
expected = next(v["digest_hex"] for v in vectors["identities"] if v["name"] == "ascii")
if Path(sys.argv[2]).read_text().strip() != expected:
    raise SystemExit("published identity digest differs from the frozen V1 vector")
PY
    )
done
