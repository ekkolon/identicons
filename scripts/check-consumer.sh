#!/usr/bin/env bash
# Qualify a fresh downstream dependency resolution outside the workspace.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
archive="$root/target/package/identicons-$version.crate"
tar -xzf "$archive" -C "$work"
package="$work/identicons-$version"

for name in LICENSE-MIT LICENSE-APACHE README.md; do
    test -f "$package/$name"
done
for seed in alice bob; do
    for suffix in "" -32 -64 -128 -256 -blocks -classic; do
        test -f "$package/docs/images/$seed$suffix.png"
    done
done
grep -Fq 'license = "MIT OR Apache-2.0"' "$package/Cargo.toml"

for toolchain in 1.85.0 stable; do
    consumer="$work/consumer-$toolchain"
    mkdir -p "$consumer/src"
    cat > "$consumer/Cargo.toml" <<EOF
[package]
name = "identicons-consumer"
version = "0.0.0"
edition = "2024"
rust-version = "1.85"
publish = false

[dependencies]
identicons = { path = "$package", default-features = false }

[features]
alloc = ["identicons/alloc"]
std = ["alloc", "identicons/std"]
png = ["std", "identicons/png"]
svg = ["identicons/svg"]
EOF
    cat > "$consumer/src/lib.rs" <<'EOF'
#[test]
fn downstream_usage() {
    use identicons::{Layout, Renderer, VisualConfig, VisualProfile};

    let config = VisualConfig::default().with_profile(VisualProfile::AvatarV1);
    let icon = config.derive(b"example.users", b"alice");
    let renderer = Renderer::new(&icon, Layout::for_profile(32, config.profile).unwrap()).unwrap();
    let mut pixels = [0; 32 * 32 * 3];
    renderer.render_rgb_into(&mut pixels).unwrap();
    assert_eq!(renderer.rgb_len(), pixels.len());

    #[cfg(feature = "alloc")]
    assert_eq!(renderer.render_rgb().unwrap(), pixels);
    #[cfg(feature = "png")]
    assert!(icon.to_png().unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
    #[cfg(feature = "svg")]
    assert!(renderer.svg().to_string().starts_with("<svg "));
}
EOF
    mkdir -p "$consumer/examples"
    # Run every Rust example as shipped in the published documentation.
    python3 - "$package/README.md" "$consumer" <<'PY'
import re
import sys
from pathlib import Path

readme = Path(sys.argv[1]).read_text(encoding="utf-8")
consumer = Path(sys.argv[2])
examples = re.findall(r"^```rust\n(.*?)^```$", readme, re.MULTILINE | re.DOTALL)
if not examples:
    raise SystemExit("README Rust examples missing")
with (consumer / "Cargo.toml").open("a", encoding="utf-8") as manifest:
    for index, code in enumerate(examples):
        name = f"readme_{index}"
        (consumer / "examples" / f"{name}.rs").write_text(code, encoding="utf-8")
        manifest.write(f'\n[[example]]\nname = "{name}"\nrequired-features = ["png"]\n')
PY
    (
        cd "$consumer"
        # Deliberately do not copy the repository lockfile. Resolve dependencies
        # on each supported toolchain, then test all effective feature sets.
        cargo "+$toolchain" test --no-default-features
        for features in alloc std png svg alloc,svg std,svg png,svg; do
            cargo "+$toolchain" test --locked --no-default-features --features "$features"
        done
        for example in examples/readme_*.rs; do
            cargo "+$toolchain" run --locked --features png --example "$(basename "$example" .rs)"
        done
        test -s alice.png
        test -s blocks.png
    )
done

# Link and execute the core with no standard library and no global allocator.
# Merely building a no_std rlib would not detect every accidental allocation.
consumer="$work/no-alloc"
mkdir -p "$consumer/src"
cat > "$consumer/Cargo.toml" <<EOF
[package]
name = "identicons-no-alloc"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
identicons = { path = "$package", default-features = false, features = ["svg"] }

[profile.release]
panic = "abort"
EOF
cat > "$consumer/src/lib.rs" <<'EOF'
#![no_std]

use core::fmt::{self, Write};
use identicons::{Identicon, IdentityHasher, Layout, Renderer, VisualProfile};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}

struct Counter(usize);

impl Write for Counter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0 += text.len();
        Ok(())
    }
}

// This export belongs only to the isolated WebAssembly test consumer.
#[unsafe(no_mangle)]
pub extern "C" fn qualify() -> u32 {
    let mut hasher = IdentityHasher::new(b"example", 5);
    hasher.update(b"al").unwrap();
    hasher.update(b"ice").unwrap();
    let icon = Identicon::from_identity(hasher.finalize().unwrap());
    assert_eq!(icon, Identicon::in_namespace(b"example", b"alice"));

    let layout = Layout::for_profile(16, VisualProfile::AvatarV1).unwrap();
    let renderer = Renderer::new(&icon, layout).unwrap();
    let mut rgb = [0; 16 * 16 * 3];
    let mut rgba = [0; 16 * 16 * 4];
    let mut indexed = [0; 2 * 16];
    renderer.render_rgb_into(&mut rgb).unwrap();
    renderer.render_rgba_into(&mut rgba).unwrap();
    renderer.render_indexed_into(&mut indexed).unwrap();

    for (offset, pixel) in rgb.chunks_exact(3).enumerate() {
        let bit = indexed[offset / 8] & (0x80 >> (offset % 8)) != 0;
        assert_eq!(bit, pixel == icon.color());
    }

    for (rgb, rgba) in rgb.chunks_exact(3).zip(rgba.chunks_exact(4)) {
        assert_eq!(rgb, &rgba[..3]);
        assert_eq!(rgba[3], 255);
    }

    let mut ascii = Counter(0);
    icon.pattern().write_ascii(&mut ascii).unwrap();
    assert_eq!(ascii.0, 15 * 16);
    let mut svg = Counter(0);
    renderer.write_svg(&mut svg).unwrap();
    assert!(svg.0 > 100);
    0
}
EOF
(
    cd "$consumer"
    CARGO_TARGET_DIR="$work/no-alloc-target" cargo +1.85.0 build \
        --release --target wasm32-unknown-unknown
)
node --input-type=module - "$work/no-alloc-target/wasm32-unknown-unknown/release/identicons_no_alloc.wasm" <<'EOF'
import { readFileSync } from 'node:fs';

const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]));
if (instance.exports.qualify() !== 0) {
    throw new Error('allocation-free consumer qualification failed');
}
console.log('allocation-free WebAssembly consumer passed');
EOF
