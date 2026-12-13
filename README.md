# identicon

Generate deterministic, GitHub-inspired avatars from bytes. The Rust library
derives a 64-byte SHA3-512 digest and renders it as a two-colour grid. The same
seed, namespace, and visual settings produce the same pixels.

The core is `no_std` and allocation-free. Enable PNG or SVG output as needed,
or render RGB8 pixels into a buffer you provide.

## Quick start

Requires Rust 1.85 or later. From your application, add a local checkout of
this repository. Adjust the path to match your directory layout.

```sh
cargo add identicon --path ../identicon --features png
```

Generate a 420 × 420 RGB8 PNG with the default mirrored 15 × 15 grid.

```rust
use identicon::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    std::fs::write("alice.png", avatar.to_png()?)?;
    Ok(())
}
```

## Customize an avatar

Use `VisualConfig` to choose a profile, symmetry, and palette. `AvatarV1`
uses a 15 × 15 grid and fits small avatars. `DenseV1` uses a 27 × 27 grid
and is easier to distinguish at 64 pixels or larger.

This example uses a dark palette and a namespaced seed. It writes pixels
into a caller-owned buffer and works with no Cargo features enabled.

```rust
use identicon::{Layout, Palette, Renderer, Symmetry, VisualConfig, VisualProfile};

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
- **Output.** Read packed rows or iterate cells through `Pattern`. RGB8
  pixels are tightly packed in row-major order. Use `rgb_len()` or
  `rgb_row_len()` to size a buffer for the full image or a single row.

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
| `cli` | The command-line tool, including `png` and `svg` |

RGB8 is the default PNG encoding. Use `PngFormat::Indexed1` with
`Renderer::to_png` to pack the two colours into one bit per pixel.
Both encodings produce the same decoded RGB pixels.
`Renderer::write_png_with_options` lets you select the encoding and
choose between fast and compact compression.

## Command line

From the repository checkout:

```sh
cargo install --path . --locked --features cli

identicon --seed alice -o alice.png
identicon --seed-file image.dat --namespace example.assets --size 128 \
  --format png-indexed --compression compact -o avatar.png
identicon --help
```

Use a numeric ID, `--seed` for UTF-8 text, or `--seed-file` for bytes
from a regular file. Use `-o -` to stream to stdout or `--info` to inspect
the digest, colour, and grid. Named files are staged beside the
destination and published after encoding succeeds. Use `--in-place`
for direct writes through a symlink or to a special file.

## Compatibility and security

The [V1 format specification](docs/formats.md) defines the byte framing and
the mapping to pixels. Seeds and namespaces are used exactly as supplied,
with no text normalization. The namespace affects the digest. The visual
profile, palette, symmetry, and layout affect the image. Encoder versions
and compression settings can change PNG file bytes while preserving pixels.

The avatar is a display hint. For an integrity check, compare the full
`IdentityDigest` with a trusted reference. Hashing a guessable seed leaves
it vulnerable to guessing. Use an opaque identifier when the original
input should stay private. [Security policy](SECURITY.md)

## Development

```sh
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo bench --locked --features png,svg --bench operations
```

See the [changelog](CHANGELOG.md) for changes and the
[engineering notes](docs/hardening.md) for benchmarks and verification.

Licensed under the [MIT License](LICENSE).
