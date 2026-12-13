# identicons-cli

Generate deterministic avatars offline with the `identicon` executable,
powered by the [identicons](https://crates.io/crates/identicons) library.

## Installation

Requires Rust 1.85 or later.

```sh
cargo install identicons-cli --locked
```

## Usage

```sh
identicon 583231
identicon --seed alice -o alice.png
identicon --seed-file image.dat --namespace example.assets --size 128 \
  --format png-indexed --compression compact -o avatar.png
identicon --seed alice --format svg -o -
identicon --seed alice --info
identicon --help
```

Supply exactly one numeric ID, UTF-8 seed, or regular seed file. Select
a visual profile, symmetry, palette, size, margin and output format
using the options listed by `--help`. Named files are staged before
publication; `--in-place` explicitly requests direct file output.

The avatar is a display hint, not authentication. Compare the full identity
digest with a trusted reference for integrity checks.

Exit status: 0 success, 1 I/O or runtime failure, 2 invalid usage.

Licensed under MIT.
