# identicons

[![Crates.io](https://img.shields.io/crates/v/identicons)](https://crates.io/crates/identicons)
[![Documentation](https://docs.rs/identicons/badge.svg)](https://docs.rs/identicons)
[![CI](https://github.com/ekkolon/identicons/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ekkolon/identicons/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.85-blue)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

`identicons` generates deterministic geometric avatars from arbitrary bytes.
Use it to give users, accounts, and other entities consistent visual
representations without storing images or relying on external services.

[CLI](https://crates.io/crates/identicons-cli) · [Specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md) · [Changelog](https://github.com/ekkolon/identicons/blob/main/CHANGELOG.md)

## Example output

The seeds `alice` and `bob`, rendered using the default configuration.

<!-- markdownlint-disable MD033 -->

| `alice` | `bob` |
| :---: | :---: |
| <img src="docs/images/alice.png" alt="Identicon for alice" width="160"> | <img src="docs/images/bob.png" alt="Identicon for bob" width="160"> |

<!-- markdownlint-enable MD033 -->

The samples below use the thumbnail layout at each size. The border
stays proportional and every grid cell gets at least one pixel.

### Alice at different sizes

| 32 × 32 | 64 × 64 | 128 × 128 | 256 × 256 |
| :---: | :---: | :---: | :---: |
| ![Alice at 32 pixels](docs/images/alice-32.png) | ![Alice at 64 pixels](docs/images/alice-64.png) | ![Alice at 128 pixels](docs/images/alice-128.png) | ![Alice at 256 pixels](docs/images/alice-256.png) |

### Bob at different sizes

| 32 × 32 | 64 × 64 | 128 × 128 | 256 × 256 |
| :---: | :---: | :---: | :---: |
| ![Bob at 32 pixels](docs/images/bob-32.png) | ![Bob at 64 pixels](docs/images/bob-64.png) | ![Bob at 128 pixels](docs/images/bob-128.png) | ![Bob at 256 pixels](docs/images/bob-256.png) |

### Choosing a pattern

For a GitHub-style silhouette, choose `BlocksV1`. Its small markings
distinguish avatars that share the same arrangement of large squares.
Choose `ClassicV1` for a completely flat grid if repeated shapes are fine.

| Profile | `alice` | `bob` | Mirrored pattern bits |
| --- | :---: | :---: | ---: |
| `BlocksV1` | ![Alice with detail](docs/images/alice-blocks.png) | ![Bob with detail](docs/images/bob-blocks.png) | 125 |
| `ClassicV1` | ![Alice on a flat grid](docs/images/alice-classic.png) | ![Bob on a flat grid](docs/images/bob-classic.png) | 15 |

The thumbnail layout and these two profiles are new since 0.2.0.
With horizontal symmetry and 64 colors, `BlocksV1` has 131 bits of
variation in the original pixels. People can still confuse similar shapes,
especially if an app scales down the image or crops it to a circle.
See the [collision model](docs/formats.md#collision-model) for assumptions
and estimates.

## Features

- Allocation-free `no_std` core with no default features
- SHA3-512 identity derivation with namespace separation
- Configurable grid profiles, symmetry, color palettes, and dimensions
- RGB8, opaque RGBA8, and packed one-bit indexed rendering
- ASCII output and optional PNG and SVG encoding

## Getting started

Requires Rust 1.85 or later.

```sh
cargo add identicons@=0.2.0 --features png
```

Generate a PNG from a seed:

```rust
use identicons::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    std::fs::write("alice.png", avatar.to_png()?)?;
    Ok(())
}
```

Use stable, opaque identifiers for seeds. Avoid sensitive personal data.

### Require a minimum pattern capacity

This example requires a build newer than 0.2.0. The check excludes color
and runs before you supply a seed.

```rust
use identicons::{VisualConfig, VisualProfile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = VisualConfig::default()
        .with_profile(VisualProfile::BlocksV1)
        .require_pattern_bits(120)
        .ok_or("profile must encode at least 120 pattern bits")?;
    let avatar = config.derive(b"", b"alice");
    std::fs::write("blocks.png", avatar.to_png()?)?;
    Ok(())
}
```

### Rendering at small sizes

For a 32-pixel avatar, `Layout::new(32, 1)` fits two pixels per cell
with the default profile. The automatic proportional margin leaves room
for one pixel per cell. For larger batches, reuse a caller-owned buffer
or stream rows to keep peak memory bounded.

For customization and rendering options, see the
[API documentation](https://docs.rs/identicons).

## Cargo features

No features are enabled by default.

| Feature | Description |
| --- | --- |
| `alloc` | Owned RGB buffers and ASCII strings |
| `std` | Standard library support, including `alloc` |
| `png` | PNG encoding, including `std` |
| `svg` | Allocation-free SVG output |

## Command-line interface

The [`identicons-cli`](https://crates.io/crates/identicons-cli) crate
provides the `identicon` executable.

```sh
cargo install identicons-cli --version '=0.2.0' --locked
identicon --seed alice -o alice.png
```

See the [CLI documentation](https://github.com/ekkolon/identicons/tree/main/cli)
for available options and examples.

## Security and compatibility

Identicons are not proofs of identity. Different inputs may produce identical
or visually similar avatars. For digest comparisons, compare the full
`IdentityDigest` against a trusted reference. Digests do not conceal guessable
inputs and must not be used for password storage or authentication.

See the [V1 specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md)
for compatibility guarantees and the
[security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md)
for security considerations and vulnerability reporting.

## License

Licensed under either of the following, at your option:

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project, as defined in the Apache License, Version 2.0,
shall be dual-licensed as above, without any additional terms or conditions.
