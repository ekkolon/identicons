# identicon

Deterministic, GitHub-inspired binary avatars for Rust. Derive a full
SHA3-512 identity and display it as a mirrored 15 × 15 avatar. The default
crate runs without `std`, an allocator, or platform services.

```rust
use identicon::{Identicon, Layout, Renderer};

let icon = Identicon::from_seed(b"alice");
let renderer = Renderer::new(&icon, Layout::new(64, 2)?)?;
let mut rgb = [0; 64 * 64 * 3];
renderer.render_rgb_into(&mut rgb)?;
assert_eq!(icon.identity().as_bytes().len(), 64);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Derive identities directly with `IdentityDigest::in_namespace` or
`IdentityHasher`. Use `VisualConfig` to select the 27 × 27 dense format,
mirroring, or a validated light, dark or custom palette. The default
profile works at small avatar sizes. Display the dense profile at 64 px
or larger for clearer cell edges. Raster layouts
preserve square cells and reject dimensions that would erase any cell.
Use `Pattern` for grids and rows without rendering.

## Features

| Feature | Adds |
| --- | --- |
| Default | Allocation-free identities, patterns, ASCII writing, and RGB8 buffers or scanlines |
| `alloc` | Allocating RGB8 and ASCII helpers |
| `std` | Standard-library integration and `alloc` |
| `png` | Streaming PNG output via `std::io::Write`, plus `std` |
| `svg` | SVG output to `core::fmt::Write`, with no allocator requirement |
| `cli` | The offline command-line binary and `png` |
| `legacy-v1` | Explicit 0.2 BLAKE3 and pixel compatibility via `legacy_v1`, plus `alloc` |

```sh
cargo install --path . --locked --features cli
identicon --seed alice -o alice.png
identicon 583231 --info
```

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

For existing BLAKE3 digests and v1 pixels, enable `legacy-v1` and change
the import to `identicon::legacy_v1::Identicon`. Add `png` for its PNG
methods. A stored BLAKE3 digest cannot be converted into a SHA3-512
identity for the original seed. Re-derive it from the original bytes.

## License

MIT
