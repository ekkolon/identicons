# identicons

[![Crates.io](https://img.shields.io/crates/v/identicons)](https://crates.io/crates/identicons)
[![Documentation](https://docs.rs/identicons/badge.svg)](https://docs.rs/identicons)
[![CI](https://github.com/ekkolon/identicons/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ekkolon/identicons/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.85-blue)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

`identicons` generates deterministic avatars from bytes. Give it a stable
account ID and you can recreate the same avatar anywhere, without storing
images or calling an external service.

[API reference](https://docs.rs/identicons) · [CLI guide](https://github.com/ekkolon/identicons/blob/main/cli/README.md) · [Format specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md) · [Changelog](https://github.com/ekkolon/identicons/blob/main/CHANGELOG.md)

## Example output

The default configuration renders `alice` and `bob` on a mirrored 15 × 15 grid.

<!-- markdownlint-disable MD033 -->

| `alice` | `bob` |
| :---: | :---: |
| <img src="docs/images/alice.png" alt="Identicon for alice" width="160"> | <img src="docs/images/bob.png" alt="Identicon for bob" width="160"> |

<!-- markdownlint-enable MD033 -->

## Getting started

Requires Rust 1.85 or later.

### Rust library

Add the library with PNG support.

```sh
cargo add identicons --features png
```

This example writes a 420 × 420 pixel avatar to `alice.png`.

```rust
use identicons::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    std::fs::write("alice.png", avatar.to_png()?)?;
    Ok(())
}
```

### Command-line interface

You can also generate the same image from your terminal with the
[CLI](https://crates.io/crates/identicons-cli). Choose a different filename
if `alice.png` already exists.

```sh
cargo install identicons-cli --locked
identicon --seed alice -o alice.png
```

The [CLI guide](https://github.com/ekkolon/identicons/blob/main/cli/README.md) covers numeric IDs, files, standard input,
output formats and custom colors.

## Customizing avatars

`VisualConfig` controls the pattern, symmetry and palette. `Layout` controls
the size and margins. Changing the layout preserves both the pattern and
the color.

> The thumbnail layout, `BlocksV1`, `ClassicV1` and the minimum pattern
> capacity check require a build newer than 0.2.0.

### Sizes and margins

These examples use the default profile and `Layout::for_thumbnail` at each
size. The border grows from one pixel at 32 × 32 to eight pixels at 256 × 256.

| Seed | 32 × 32 | 64 × 64 | 128 × 128 | 256 × 256 |
| --- | :---: | :---: | :---: | :---: |
| `alice` | ![Alice at 32 pixels](docs/images/alice-32.png) | ![Alice at 64 pixels](docs/images/alice-64.png) | ![Alice at 128 pixels](docs/images/alice-128.png) | ![Alice at 256 pixels](docs/images/alice-256.png) |
| `bob` | ![Bob at 32 pixels](docs/images/bob-32.png) | ![Bob at 64 pixels](docs/images/bob-64.png) | ![Bob at 128 pixels](docs/images/bob-128.png) | ![Bob at 256 pixels](docs/images/bob-256.png) |

Use `--thumbnail` in the CLI to reproduce a sample.

```sh
identicon --seed bob --size 64 --thumbnail -o bob-64.png
```

The thumbnail layout rounds cell boundaries to whole pixels. Cell widths
and heights can differ by one pixel. For uniform squares, use
`Layout::for_profile` or set the margin explicitly with `Layout::new`.

### Pattern profiles

`AvatarV1` is the default. Choose `DenseV1` for a finer 27 × 27 grid.
For a GitHub-style silhouette, `BlocksV1` adds small markings to a 5 × 5
pattern. `ClassicV1` keeps the squares solid and repeats shapes more often.

| Profile | `alice` | `bob` | Mirrored pattern bits |
| --- | :---: | :---: | ---: |
| `BlocksV1` | ![Alice with detail](docs/images/alice-blocks.png) | ![Bob with detail](docs/images/bob-blocks.png) | 125 |
| `ClassicV1` | ![Alice on a flat grid](docs/images/alice-classic.png) | ![Bob on a flat grid](docs/images/bob-classic.png) | 15 |

### Minimum pattern capacity

Use `require_pattern_bits` to reject a configuration with too few pattern
bits. The check excludes color. This example renders the `BlocksV1` sample
above and requires at least 120 bits.

```rust
use identicons::{Layout, PngFormat, Renderer, VisualConfig, VisualProfile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = VisualConfig::default()
        .with_profile(VisualProfile::BlocksV1)
        .require_pattern_bits(120)
        .ok_or("profile must encode at least 120 pattern bits")?;
    let avatar = config.derive(b"", b"alice");
    let layout = Layout::for_thumbnail(160, config.profile)?;
    let renderer = Renderer::new(&avatar, layout)?;
    std::fs::write("blocks.png", renderer.to_png(PngFormat::Rgb8)?)?;
    Ok(())
}
```

## Cargo features

The default build is allocation-free and supports `no_std`. It includes
SHA3-512 identity derivation, namespaces and rendering into caller-owned
RGB8, RGBA8 and packed one-bit buffers.

| Feature | Adds |
| --- | --- |
| `alloc` | Owned RGB buffers and ASCII strings |
| `std` | Standard library support, including `alloc` |
| `png` | RGB8 and indexed PNG encoding, including `std` |
| `svg` | Allocation-free SVG output |

## Compatibility and security

The [V1 specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md) defines how a namespace, seed
and visual settings map to pixels. Use stable, opaque identifiers as
seeds. Separate namespaces let you give the same identifier different
avatars in different contexts.

Similar shapes can be hard to distinguish, especially after cropping or
resizing. The [collision model](https://github.com/ekkolon/identicons/blob/main/docs/formats.md#collision-model) covers
exact pixel matches. Never use an avatar to authenticate a user.

A public avatar or digest can expose guessable inputs. See the
[security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md) for guidance and vulnerability reporting.

## License

You may use this software under either license.

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project, as defined in the Apache License, Version 2.0,
shall be dual-licensed as above, without any additional terms or conditions.
