# identicons

Deterministic identicon generation for Rust. Turn arbitrary bytes into
GitHub-inspired geometric avatars without a network connection.

[crates.io](https://crates.io/crates/identicons) · [API documentation](https://docs.rs/identicons) · [Command-line tool](https://crates.io/crates/identicons-cli)

- Allocation-free `no_std` core with no default Cargo features.
- SHA3-512 identity digests, with optional application namespaces.
- Configurable grid, symmetry, palette and image dimensions.
- RGB8 rendering into caller-owned buffers; optional streaming PNG and SVG output.

## Quick start

Requires Rust 1.85 or later. Enable PNG output for this example:

```sh
cargo add identicons --features png
```

Generate a 420 × 420 RGB8 PNG with the default mirrored 15 × 15 grid.

```rust
use identicons::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    std::fs::write("alice.png", avatar.to_png()?)?;
    Ok(())
}
```

## Customize an avatar

Use `VisualConfig` to choose a profile, symmetry, and palette. `AvatarV1`
uses a 15 × 15 grid for compact avatars. `DenseV1` uses a 27 × 27 grid
for greater visual capacity; larger display sizes help preserve its detail.

This example uses a dark palette and a namespaced seed. It writes pixels
into a caller-owned buffer and works with no Cargo features enabled.

```rust
use identicons::{Layout, Palette, Renderer, Symmetry, VisualConfig, VisualProfile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = VisualConfig {
        profile: VisualProfile::DenseV1,
        symmetry: Symmetry::Vertical,
        palette: Palette::DARK,
    };

    let avatar = config.derive(b"example.profiles", b"alice");
    let layout = Layout::for_profile(64, config.profile)?;
    let renderer = Renderer::new(&avatar, layout)?;

    let mut pixels = [0; 64 * 64 * 3];
    renderer.render_rgb_into(&mut pixels)?;
    Ok(())
}
```

- **Layout.** `Layout::for_profile` scales the margin while keeping every
  cell visible. Use `Layout::new` to set a minimum margin in pixels. The
  renderer rejects layouts that cannot fit the grid, and the maximum
  edge is 8,192 pixels.
- **Colour.** Use `Palette::LIGHT`, `Palette::DARK`, or `Palette::new` with
  1, 2, 4, 8, 16, 32, or 64 unique RGB colours. Each foreground must meet
  the 3:1 contrast threshold against the background.
- **Output.** Read packed pattern rows or iterate cells through `Pattern`.
  RGB8 pixels are tightly packed in row-major order. Use `Renderer::rgb_len`
  or `Renderer::rgb_row_len` to size a buffer for the full image or one row.

Use `kind()` on palette, layout, render and PNG errors to handle failures
programmatically. For example, `RenderErrorKind::Buffer` reports both the
supplied and required lengths in bytes.

## Identity digests

Use `IdentityDigest` when you need the full 64-byte fingerprint independently
of the avatar. Namespaces separate inputs belonging to different applications
or purposes. Neither the seed nor the namespace is normalized.

```rust
use identicons::IdentityDigest;

let digest = IdentityDigest::in_namespace(b"example.profiles", b"alice");
let bytes = digest.as_bytes();
assert_eq!(bytes.len(), 64);
```

Store `IdentityDigest::FORMAT` alongside the digest when multiple formats
share storage. The 64 bytes alone carry no version tag.

`IdentityDigest::from_user_id(namespace, 42)` hashes the bytes `b"42"`.
If numeric IDs and usernames are separate in your application, give them
different namespaces, such as `b"app.users.id"` and `b"app.users.name"`.

For inputs with a known byte length, `IdentityHasher` supports incremental
hashing. An oversized chunk leaves the state unchanged. Finalization
requires exactly the declared number of bytes.

## Cargo features

The default feature set is empty. The core includes digest and pattern
derivation, ASCII output to a formatter, and RGB8 rendering into
caller-owned buffers.

| Feature | Enables |
| --- | --- |
| `alloc` | Owned RGB8 buffers and ASCII strings |
| `std` | Standard library support, including `alloc` |
| `png` | Streaming RGB8 and one-bit indexed PNG, including `std` |
| `svg` | Streaming SVG to `core::fmt::Write` without heap allocation |

Use `Identicon::write_png` or `Renderer::write_png` to encode directly into
an `std::io::Write` destination. For a smaller pixel representation, pass
`PngFormat::Indexed1` to `Renderer::to_png`. Both RGB8 and one-bit indexed PNG
decode to the same RGB pixels. `Renderer::write_png_with_options` also
allows choosing fast or compact compression.

## Command line

The separate [`identicons-cli`](https://crates.io/crates/identicons-cli) crate
installs the `identicon` executable. It is not a library feature or dependency.

```sh
cargo install identicons-cli --locked
identicon --seed alice -o alice.png
```

See the [CLI documentation](https://github.com/ekkolon/identicons/tree/main/cli) for usage and configuration.

## Compatibility and security

The [V1 format specification](docs/formats.md) defines the identity framing
and visual mapping. The [conformance vectors](tests/conformance-v1.json)
include inputs, colours, grids and RGB8 checksums. Identical seed, namespace, visual settings and layout
produce identical pixels. PNG encoder versions and compression settings may
change the encoded file bytes without changing those pixels.

**An identicon is a visual hint, not proof of identity.** Different inputs
can produce the same image, and similar images can be mistaken for one another.
For integrity checks, compare the full `IdentityDigest` with a trusted reference.
SHA3-512 does not conceal guessable inputs; use opaque identifiers rather than
sensitive or predictable personal data. Do not use these digests for password
storage or authentication.

See the [security policy](SECURITY.md) and [collision model](docs/formats.md#collision-model) for details and vulnerability reporting.

## Development and license

```sh
cargo test --workspace --locked --all-features
cargo test -p identicons --locked --no-default-features
cargo bench -p identicons --locked --features png,svg --bench operations
```

See the [changelog](CHANGELOG.md) for changes and the
[engineering notes](docs/hardening.md) for benchmarks and verification.

Licensed under the [MIT License](LICENSE).
