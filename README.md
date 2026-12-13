# identicon

Deterministic, GitHub-inspired binary avatars for Rust. Derive a full
SHA3-512 identity and display it as a mirrored 15 × 15 avatar. The default
crate runs without `std`, an allocator, or platform services.

```rust
use identicon::{Identicon, Layout, Renderer};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let icon = Identicon::from_seed(b"alice");
    let renderer = Renderer::new(&icon, Layout::new(64, 2)?)?;
    let mut rgb = [0; 64 * 64 * 3];
    renderer.render_rgb_into(&mut rgb)?;
    Ok(())
}
```

Derive identities directly with `IdentityDigest::in_namespace` or
`IdentityHasher`. The two visual format v1 profiles are `AvatarV1` (15 × 15)
and `DenseV1` (27 × 27). Use `VisualConfig` to select a profile, mirroring,
or a validated light, dark or custom palette. Choose the default avatar
for small sizes and display the dense profile at 64 px or larger for
clearer cell edges. Raster layouts preserve square cells and reject
dimensions that would erase any cell.
Use `Pattern` for grids and rows without rendering.

For a namespaced avatar with a custom palette and a layout that fits the
grid at the requested size:

```rust
use identicon::{Layout, Palette, Renderer, Symmetry, VisualConfig, VisualProfile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = VisualConfig {
        profile: VisualProfile::DenseV1,
        symmetry: Symmetry::Vertical,
        palette: Palette::new(&[[250, 250, 250], [255, 215, 0]], [24; 3])?,
    };
    let icon = options.derive(b"example.profiles", b"alice");
    let layout = Layout::for_profile(64, options.profile)?;
    let renderer = Renderer::new(&icon, layout)?;
    let mut rgb = [0; 64 * 64 * 3];
    renderer.render_rgb_into(&mut rgb)?;
    Ok(())
}
```

## Features

| Feature | Adds |
| --- | --- |
| Default | Allocation-free identities, patterns, ASCII writing, and RGB8 buffers or scanlines |
| `alloc` | Allocating RGB8 and ASCII helpers |
| `std` | Standard-library integration and `alloc` |
| `png` | Streaming RGB8 or one-bit indexed PNG via `std::io::Write`, plus `std` |
| `svg` | SVG output to `core::fmt::Write`, with no allocator requirement |
| `cli` | The offline command-line binary, `png`, and `svg` |

```sh
cargo install --path . --locked --features cli
identicon --seed alice -o alice.png
identicon 583231 --info
identicon --seed alice --size 64 --theme dark --format png-indexed -o avatar.png
identicon --seed alice --namespace example.profiles --profile dense --size 128 \
  --symmetry vertical --foreground 'fafafa,ffd700' --background '181818' \
  --format svg -o avatar.svg
```

`--margin` sets the minimum border in pixels. The automatic margin scales
with size and leaves enough space for every cell. `--foreground` accepts
1, 2, 4, 8, 16, 32, or 64 unique entries. When using a custom background,
each foreground must meet the 3:1 contrast rule. Palette sizes below 64
use fewer colour bits. The namespace affects identity derivation.
Profile, symmetry, palette, and output settings affect presentation.

PNG defaults to RGB8. Use `--format png-indexed` or
`Renderer::write_png_with_format` or `Renderer::to_png` with
`PngFormat::Indexed1` for direct one-bit palette encoding with the same decoded RGB values. Consumers
that inspect the IHDR colour type or a raw decoder buffer can continue
to request RGB8.

### Binary seeds and output policy

```sh
identicon --seed-file image.dat --namespace example.assets --size 128 \
  --format png-indexed --compression compact -o avatar.png
```

`--seed-file` reads a regular file in bounded chunks using the V1
streaming hasher. The input should remain stable while it is being
read. The same bytes and namespace produce the same identity as the
library API. `--seed`, `--seed-file`, and the numeric ID are alternative
input sources.

PNG's default `fast` compression favours latency. Select `compact` for
a smaller file at higher CPU cost. Library callers can use
`Renderer::write_png_with_options` with `PngOptions`, or write an SVG
directly to an I/O writer using `write!(output, "{}", renderer.svg())`.

Named file output is staged in the destination directory and published
after encoding and flushing. Use `--in-place` when intentionally writing
through a symlink or to a special file. That mode can leave a partial
file after an I/O error. Staged output protects the destination from
failed encodes. It does not synchronize the file or directory for
power-loss durability. Standard output is streamed directly.

The crate uses Rust 1.85+ and edition 2024. The repository lockfile covers
reproducible CLI and CI builds. Library consumers resolve dependencies
with their own Cargo lockfile.

## Security and stability

Use the full digest with an authenticated protocol where identity matters.
An identicon is a lossy display hint. The default avatar has 126 nominal
visual bits, with an ideal-model union bound of 5.88 × 10^−21 for an exact
collision among one billion distinct inputs. Deliberate searches and
perceptual similarity are different problems. A namespace separates
application contexts. Deterministic hashing still exposes guessable seeds
to dictionary recovery.

[Identity and visual formats](docs/formats.md) specify bytes, palette,
geometry, compatibility and collision models. [Engineering
ledger](docs/hardening.md) records qualification and benchmark evidence.
[Security policy](SECURITY.md) explains private disclosure.

## Migrating from 0.2

The default identity and pixels change. `Identicon::identity()` returns a
typed 64-byte SHA3-512 digest. Use `as_bytes()`, `to_hex()` or formatting
for explicit conversions. Use `Identicon::from_identity` for a digest
already known to use identity v1, and `icon.pattern().is_filled()` for
shape access. The old fixed-size RGB method becomes
`Renderer::with_default_layout(&icon).render_rgb()` with the `alloc`
feature. Enable `png` or `cli` explicitly. The CLI's `--info` digest
label changes to `sha3-512`.

Re-derive identities from the original seed bytes when migrating old stored
digests. Each format hashes the seed independently.

## License

MIT
