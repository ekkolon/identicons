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
test -f "$package/docs/images/alice.png"
test -f "$package/docs/images/bob.png"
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
    use identicons::{Identicon, Layout, Renderer, VisualConfig, VisualProfile};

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
    (
        cd "$consumer"
        # Deliberately do not copy the repository lockfile. Resolve dependencies
        # on each supported toolchain, then test all effective feature sets.
        cargo "+$toolchain" test --no-default-features
        for features in alloc std png svg alloc,svg std,svg png,svg; do
            cargo "+$toolchain" test --locked --no-default-features --features "$features"
        done
    )
done
