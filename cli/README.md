# identicon

Generate a PNG or SVG avatar locally from a numeric ID, text, a file or
standard input. The default format is PNG.

## Installation

Install [`identicons-cli`](https://crates.io/crates/identicons-cli) with
Rust 1.85 or later. The executable is named `identicon`.

```sh
cargo install identicons-cli --locked
```

Generate `42.png` in the current directory. The default image is 420 × 420
pixels. Run the examples in a fresh directory. The CLI refuses to overwrite
files by default.

```sh
identicon 42
```

> **Version availability**
>
> Version 0.2.0 supports `avatar` and `dense`. For `blocks`, `classic`,
> `--min-pattern-bits` and `--thumbnail`, use a build that lists them in
> `identicon --help`. To run those examples from this repository, replace
> `identicon` with `cargo run --locked --package identicons-cli --`.

## Choose one input

Supply exactly one source. These filenames apply to PNG output when
you omit `--output`.

| Input                      | Argument             | Default filename |
| :------------------------- | :------------------- | :--------------- |
| Unsigned 64-bit decimal ID | `42`                 | `42.png`         |
| UTF-8 text                 | `--seed alice`       | `identicon.png`  |
| Regular file               | `--seed-file 42.png` | `identicon.png`  |
| Standard input             | `--stdin-bytes 5`    | `identicon.png`  |

### Numeric IDs and text

The CLI converts numeric IDs to decimal without leading zeros. With the
same namespace, `identicon 0042` and `identicon --seed 42` use the same
seed bytes. Use `--seed 0042` to preserve the zeros.

Use separate namespaces when account IDs and usernames can overlap.

```sh
identicon 42 --namespace app.accounts --output account.png
identicon --seed 42 --namespace app.names --output username.png
```

### Files and standard input

`--seed-file` hashes the entire file, including metadata. It never decodes
an image. This example uses the bytes of the PNG created above as a new
seed. Keep the file unchanged while the command reads it.

```sh
identicon --seed-file 42.png --output from-file.png
```

`--stdin-bytes` requires a non-interactive stream of exactly the declared
length followed by EOF. Count bytes, including any newline. In a POSIX
shell, these commands supply the same five bytes and produce identical
images.

```sh
identicon --seed alice --output from-text.png
printf '%s' alice | identicon --stdin-bytes 5 --output from-stdin.png
```

## Customise the image

The default profile uses a mirrored 15 × 15 grid on a light background.
This command selects a denser grid and a dark background.

```sh
identicon --seed alice --profile dense --theme dark --size 128 --output dense.png
```

| Option               | Value                                                              | Default          |
| :------------------- | :----------------------------------------------------------------- | :--------------- |
| `--profile`          | `avatar`, `dense`, `blocks` or `classic`                           | `avatar`         |
| `--symmetry`         | `horizontal` (left to right), `vertical` (top to bottom) or `none` | `horizontal`     |
| `--min-pattern-bits` | Minimum pattern capacity, 0 to 512                                 | Off              |
| `--size`             | Edge in pixels, from the grid width to 8,192                       | `420`            |
| `--margin`           | Minimum border in pixels on each side                              | Scaled to fit    |
| `--thumbnail`        | Narrow border with rounded cell boundaries                         | Off              |
| `--theme`            | `light` or `dark`                                                  | `light`          |
| `--foreground`       | Comma-separated RGB hex colours                                    | Theme palette    |
| `--background`       | One RGB hex colour                                                 | Theme background |
| `--namespace`        | UTF-8 text                                                         | Empty string     |

### Pattern capacity

The table counts pattern bits before blank handling. Both reflection
directions have the same capacity.

| Profile   |    Grid | Mirrored bits | Bits without symmetry |
| :-------- | ------: | ------------: | --------------------: |
| `avatar`  | 15 × 15 |           120 |                   225 |
| `dense`   | 27 × 27 |           378 |                   729 |
| `blocks`  | 25 × 25 |           125 |                   225 |
| `classic` |   5 × 5 |            15 |                    25 |

The `dense` grid has 729 cells without reflection, but the identity digest
limits the capacity check to 512 bits. The check excludes colour.
Increasing the image size adds no pattern bits.

Use `blocks` for a 5 × 5 silhouette with fine detail. The following
command requires at least 120 pattern bits. Mirrored `blocks` provides
125, while mirrored `classic` provides only 15.

```sh
identicon --seed alice --profile blocks --min-pattern-bits 120 \
  --size 128 --thumbnail --output blocks-128.png
```

If the selected profile and symmetry fall short, the command exits with
status 2 before reading a seed file or standard input.

### Size and margins

Each grid cell needs at least one pixel. At 32 × 32 pixels, the 27 × 27
`dense` profile permits a margin of at most two pixels per side.

By default, the renderer uses uniform square cells and adds any leftover
space to the margins. With the default `avatar` profile at 32 × 32 pixels,
the automatic margin leaves room for one pixel per cell. A one-pixel
margin lets each cell occupy 2 × 2 pixels.

```sh
identicon --seed alice --size 32 --margin 1 --output margin-32.png
```

`--thumbnail` sets a border of roughly one pixel per 32 pixels of image
width. It rounds cell boundaries to whole pixels, so cell widths and
heights can differ by one pixel. It conflicts with `--margin`. At this
size and profile, both commands produce the same pixels.

```sh
identicon --seed alice --size 32 --thumbnail --output thumbnail-32.png
```

### Custom colours

A custom palette takes 1, 2, 4, 8, 16, 32 or 64 distinct foreground
colours. Every entry needs at least 3:1 contrast against the background.
If you set only `--background`, the entire theme palette must meet this
threshold. Use `RRGGBB` or `#RRGGBB`. In a shell, quote values
that start with `#`.

```sh
identicon --seed alice --foreground '#17365d,#722040' \
  --background '#ffffff' --output custom.png
```

## Write a file or pipe the result

`--format` selects the encoder regardless of the filename. With no
`--output` argument, SVG uses the same default names as PNG with the
extension changed to `.svg`.

| Option            | Value                                | Default            |
| :---------------- | :----------------------------------- | :----------------- |
| `--format`        | `png`, `png-indexed` or `svg`        | `png`              |
| `--compression`   | `fast` or `compact` for PNG only     | `fast`             |
| `--output` (`-o`) | File path or `-` for standard output | Derived from input |

Both PNG formats decode to the same RGB pixels. Indexed PNG uses one bit
per pixel. These commands write an indexed PNG and print SVG to standard
output. The CLI refuses to write binary PNG data to an interactive terminal.

```sh
identicon --seed alice --format png-indexed --compression compact \
  --output indexed.png
identicon --seed alice --format svg --output -
```

### Replacing files

By default the CLI stages a new file beside its destination and publishes
it only after encoding and flushing succeed. This applies to implicit
filenames too. Use `--force` to replace an existing regular file.

Use `--in-place` only for a direct write, such as writing through a symlink.
It can truncate an existing file or leave a partial image on failure.
The flags `--force` and `--in-place` are mutually exclusive. Both require
a file destination.
Shell redirection with `>` can truncate a file before the CLI starts.

With `--seed-file`, choose a different output file. The CLI checks
existing regular files for aliases. Keep both paths stable while it runs.

## Inspect an avatar

```sh
identicon --seed alice --info
```

`--info` prints the SHA3-512 identity digest, foreground colour and grid
to standard output. For scripts, use `--info-json`.

```sh
identicon --seed alice --info-json
```

Both flags skip image output unless you specify a file with
`--output`. They cannot be combined with each other or with `--output -`.
When writing an image, the CLI emits metadata only after the file write
succeeds. A subsequent stdout failure can leave the image on disk.

| JSON field                 | Meaning                                                       |
| :------------------------- | :------------------------------------------------------------ |
| `schema_version`           | Integer, currently `1`                                        |
| `identity_format`          | Identity format identifier                                    |
| `digest`                   | 128 lowercase hexadecimal characters                          |
| `foreground`, `background` | RGB colours in `#RRGGBB` notation                             |
| `edge`                     | Image width and height in pixels                              |
| `grid`                     | Array of rows, with `#` for foreground and `.` for background |

Check the schema version and tolerate additional fields. The grid
describes cells before scaling and excludes margins.

## Exit status

| Code | Meaning                                    |
| ---: | ------------------------------------------ |
|    0 | Success, including help and version output |
|    1 | Runtime or I/O failure                     |
|    2 | Invalid arguments or image settings        |

## Privacy

Shell history and process listings can expose command-line arguments.
A public avatar or digest also lets someone test guesses for the seed.
Use opaque identifiers and never rely on an image to authenticate a user.

See the [Rust library](https://crates.io/crates/identicons), [V1 format](https://github.com/ekkolon/identicons/blob/main/docs/formats.md)
and [security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md).

## License

You may use this software under either the [MIT License](LICENSE-MIT)
or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project, as defined in the Apache License, Version 2.0,
shall be dual-licensed as above, without any additional terms or conditions.
