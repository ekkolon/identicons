# identicons

[![Crates.io](https://img.shields.io/crates/v/identicons)](https://crates.io/crates/identicons)
[![Documentation](https://docs.rs/identicons/badge.svg)](https://docs.rs/identicons)
[![CI](https://github.com/ekkolon/identicons/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ekkolon/identicons/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.85-blue)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

`identicons` generates geometric avatars locally from account IDs, text or
arbitrary bytes. The same seed, namespace and rendering settings reproduce
the same pixels without an image store or a network request.

[API reference](https://docs.rs/identicons) · [CLI guide](https://github.com/ekkolon/identicons/blob/main/cli/README.md) · [Format specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md) · [Changelog](https://github.com/ekkolon/identicons/blob/main/CHANGELOG.md)

## Example output

The seeds `alice` and `bob` use the default 15 × 15 grid with left-to-right
symmetry. Each image is 420 × 420 pixels, displayed here at 160 × 160.

<!-- markdownlint-disable MD033 -->

|                                 `alice`                                 |                                `bob`                                |
| :---------------------------------------------------------------------: | :-----------------------------------------------------------------: |
| <img src="docs/images/alice.png" alt="Identicon for alice" width="160"> | <img src="docs/images/bob.png" alt="Identicon for bob" width="160"> |

<!-- markdownlint-enable MD033 -->

## Getting started

Requires Rust 1.85 or later.

### Rust library

In a Rust project, enable PNG output.

```sh
cargo add identicons --features png
```

Save this as `src/main.rs` and run `cargo run`. The example creates
`alice.png` in the working directory and fails if the file already exists.

```rust
use std::fs::File;

use identicons::Identicon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let avatar = Identicon::from_seed(b"alice");
    avatar.write_png(File::create_new("alice.png")?)?;
    Ok(())
}
```

### Command-line interface

Install the [`identicons-cli`](https://crates.io/crates/identicons-cli)
crate. Its executable is named `identicon`.

```sh
cargo install identicons-cli --locked
```

Generate the second sample without writing Rust code.

```sh
identicon --seed bob --output bob.png
```

See the [CLI guide](https://github.com/ekkolon/identicons/blob/main/cli/README.md)
for numeric IDs, files, standard input, output formats and custom colours.

## Customising avatars

`VisualConfig` selects a pattern profile, symmetry and palette.
`Layout` changes the size and margins while preserving the pattern and colour.

> **Version availability**
>
> Version 0.2.0 includes `AvatarV1` and `DenseV1`. The source tree also
> includes `BlocksV1`, `ClassicV1`, `Layout::for_thumbnail` and
> `VisualConfig::require_pattern_bits`.

### Sizes and margins

Both rows use the default profile. Each image was rendered at the size
shown, with margins of 1, 2, 4 and 8 pixels respectively.

| Seed    |                     32 × 32                     |                     64 × 64                     |                     128 × 128                     |                     256 × 256                     |
| :------ | :---------------------------------------------: | :---------------------------------------------: | :-----------------------------------------------: | :-----------------------------------------------: |
| `alice` | ![Alice at 32 pixels](docs/images/alice-32.png) | ![Alice at 64 pixels](docs/images/alice-64.png) | ![Alice at 128 pixels](docs/images/alice-128.png) | ![Alice at 256 pixels](docs/images/alice-256.png) |
| `bob`   |   ![Bob at 32 pixels](docs/images/bob-32.png)   |   ![Bob at 64 pixels](docs/images/bob-64.png)   |   ![Bob at 128 pixels](docs/images/bob-128.png)   |   ![Bob at 256 pixels](docs/images/bob-256.png)   |

Reproduce Bob’s 64 × 64 sample with a two-pixel margin.

```sh
identicon --seed bob --size 64 --margin 2 --output bob-64.png
```

`Layout::new(64, 2)` gives the same result in Rust. Explicit margins are
minimums. If the grid cannot fill the remaining area with uniform square
cells, the renderer adds the leftover pixels to the margins.

`Layout::for_thumbnail` (`--thumbnail` in the CLI) chooses these margins
automatically. At intermediate sizes it rounds grid boundaries to whole
pixels, so cell widths and heights can differ by one pixel.

### Pattern profiles

| Rust profile         | CLI name  |    Grid | Mirrored pattern bits |
| :------------------- | :-------- | ------: | --------------------: |
| `AvatarV1` (default) | `avatar`  | 15 × 15 |                   120 |
| `DenseV1`            | `dense`   | 27 × 27 |                   378 |
| `BlocksV1`           | `blocks`  | 25 × 25 |                   125 |
| `ClassicV1`          | `classic` |   5 × 5 |                    15 |

For a GitHub-style silhouette, choose `BlocksV1` or `ClassicV1`. Both have
a 5 × 5 arrangement of large squares. `BlocksV1` uses a finer grid to add
small markings. `ClassicV1` leaves the squares solid. Neither profile
reproduces GitHub’s output for a given account.

| Profile     |                        `alice`                         |                       `bob`                        |
| :---------- | :----------------------------------------------------: | :------------------------------------------------: |
| `BlocksV1`  |   ![Alice with detail](docs/images/alice-blocks.png)   |   ![Bob with detail](docs/images/bob-blocks.png)   |
| `ClassicV1` | ![Alice on a flat grid](docs/images/alice-classic.png) | ![Bob on a flat grid](docs/images/bob-classic.png) |

### Minimum pattern capacity

Call `require_pattern_bits` after choosing the profile and symmetry. It
returns `None` if they fall short. The check counts pattern bits before
blank handling, excludes colour and caps the result at the 512-bit digest
length. It cannot increase the entropy of a seed.

With the library from this checkout and the `png` feature enabled, this
example renders the 160 × 160 `alice` sample from the `BlocksV1` row.

```rust
use std::fs::File;

use identicons::{Layout, Renderer, VisualConfig, VisualProfile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = VisualConfig::default()
        .with_profile(VisualProfile::BlocksV1)
        .require_pattern_bits(120)
        .ok_or("profile must encode at least 120 pattern bits")?;
    let avatar = config.derive(b"", b"alice");
    let layout = Layout::for_thumbnail(160, config.profile)?;
    let renderer = Renderer::new(&avatar, layout)?;
    renderer.write_png(File::create_new("blocks.png")?)?;
    Ok(())
}
```

## Cargo features

No features are enabled by default. The allocation-free `no_std` core includes
SHA3-512 identity derivation, namespaces and rendering into caller-owned
RGB8, opaque RGBA8 and packed one-bit buffers.

| Feature | Adds                                           |
| :------ | :--------------------------------------------- |
| `alloc` | Owned RGB buffers and ASCII strings            |
| `std`   | Standard library support, including `alloc`    |
| `png`   | RGB8 and indexed PNG encoding, including `std` |
| `svg`   | Allocation-free SVG output                     |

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

You may use this software under either the [MIT License](LICENSE-MIT)
or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project, as defined in the Apache License, Version 2.0,
shall be dual-licensed as above, without any additional terms or conditions.
