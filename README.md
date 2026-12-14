# identicons

Generate a geometric avatar from any sequence of bytes in Rust. Give the
same user the same avatar across sessions without storing an image or
contacting a service.

The library works in `no_std` projects. By default it needs no allocator.
See the [API documentation](https://docs.rs/identicons/) for the full
library reference. For shell scripts, install
[`identicons-cli`](https://crates.io/crates/identicons-cli) with
`cargo install identicons-cli --locked`. The executable is `identicon`.

## Write a PNG

Add [`identicons`](https://crates.io/crates/identicons) to your project
with the `png` feature enabled. The library requires Rust 1.85 or later.

```sh
cargo add identicons@0.2 --features png
```

Alternatively, add the dependency to `Cargo.toml` directly.

```toml
[dependencies]
identicons = { version = "0.2", features = ["png"] }
```

This program writes a 420 × 420 PNG. The default profile uses a 15 × 15
grid with left-to-right symmetry on a light background.

```rust
use identicons::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    std::fs::write("alice.png", avatar.to_png()?)?;
    Ok(())
}
```

For a numeric account ID, use `Identicon::from_user_id(42)`. It produces
the same avatar as `Identicon::from_seed(b"42")`.

## Choose a seed

Use a stable, opaque account ID so users can change their display names
without changing their avatars. If your application accepts both account
numbers and usernames, give each kind of identifier its own namespace.

```rust
use identicons::IdentityDigest;

fn main() {
    let account = IdentityDigest::from_user_id(b"app.accounts", 42);
    let username = IdentityDigest::in_namespace(b"app.names", b"42");
    assert_ne!(account, username);
}
```

The digest covers the exact namespace and seed bytes. The library does no
text normalisation. To hash a stream, give `IdentityHasher::new` the namespace
and total seed length in bytes. An oversized update leaves the state unchanged.
`finalize` succeeds only after you supply the declared length.

**Never use an avatar to authenticate someone.** Different inputs can produce
identical or similar images. Anyone who knows the namespace can test guesses
for a predictable seed. See the [security policy](SECURITY.md) for guidance
on private data and integrity checks.

## Render into a buffer

Use `VisualConfig` to choose the grid, symmetry and palette. This example
renders a 27 × 27 grid into a 64 × 64 RGB buffer with a dark background
and top-to-bottom symmetry. It works with all Cargo features disabled.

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

`Layout::for_profile` scales the margin to fit the grid. For a minimum
margin in pixels, use `Layout::new(edge, margin)`. Call `validate_for`
to check the fit before reading a large input. The maximum edge is
8,192 pixels, and every cell needs at least one pixel per side.

Use `rgb_len()` for a full image or `rgb_row_len()` for one scanline.
Both methods return the exact number of bytes required. `render_rgb_row`
accepts a zero-based row index. To draw the grid yourself, iterate over
`avatar.pattern().cells()` in row-major order.

For custom colours, pass a slice of distinct RGB8 foregrounds and a background
to `Palette::new`. The number of foregrounds must be a power of two between
1 and 64. Each foreground needs at least 3:1 contrast against the background.
Palette, layout, rendering and PNG errors expose a `kind()` method for
programmatic handling.

## Cargo features

The default feature set is empty. Digest computation, grid generation,
ASCII formatting and rendering into caller-owned RGB8 buffers are always
available.

| Feature | Adds | Also enables |
| --- | --- | --- |
| `alloc` | Owned RGB8 buffers and ASCII strings | None |
| `std` | Standard library support | `alloc` |
| `png` | RGB8 and one-bit indexed PNG encoding | `std` |
| `svg` | SVG output through `core::fmt::Write` or `Display` | None |

Use `write_png` with any writer that implements `std::io::Write`. To encode a
two-colour image with one bit per pixel, pass `PngFormat::Indexed1` to
`Renderer::to_png` or `Renderer::write_png_with_format`. Both PNG formats
decode to the same RGB pixels. Use `Renderer::write_png_with_options` to
choose between fast and compact compression.

## Compatibility

Keep the seed, namespace, profile, symmetry, palette and layout fixed to
reproduce V1 pixels. PNG bytes can vary with compression and encoder versions.
If you store digests in more than one format, save `IdentityDigest::FORMAT`
alongside the 64 bytes or their hex representation.

The [V1 specification](docs/formats.md) and [test vectors](tests/conformance-v1.json)
describe how to reproduce the output in another language.

See the [changelog](CHANGELOG.md) for migration notes and the
[maintainer guide](docs/hardening.md) for tests and benchmarks.

## License

You may use this software under either the [MIT License](LICENSE-MIT)
or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

## Contributions

Unless you explicitly state otherwise, any contribution you intentionally
submit for inclusion in this project, as defined in the Apache License,
Version 2.0, is dual-licensed under the same terms, without additional
terms or conditions.
