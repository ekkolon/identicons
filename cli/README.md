# identicon

Create a PNG or SVG avatar from a number, a string or the contents of a file.
The command runs locally and writes a PNG by default.

## Installation

Install [`identicons-cli`](https://crates.io/crates/identicons-cli) from
crates.io with Rust 1.85 or later. The executable is called `identicon`.

```sh
cargo install identicons-cli --version '=0.2.0' --locked
```

To create your first avatar, run the following command.

```sh
identicon --seed alice -o alice.png
```

## Choose one input

| Input | Example | Default output |
| --- | --- | --- |
| Unsigned 64-bit ID | `identicon 42` | `42.png` |
| UTF-8 text | `identicon --seed alice` | `identicon.png` |
| Regular file | `identicon --seed-file photo.jpg` | `identicon.png` |
| Standard input | `printf alice \| identicon --stdin-bytes 5` | `identicon.png` |

`--seed-file` reads the file as a stream of bytes. For a photo, that
includes the metadata. The command does not decode or resize the source
image. Keep the file unchanged while the command reads it.

Use `--stdin-bytes` for binary input from a pipe with a known byte length.
The command checks the exact length and requires EOF. It does not spool
unknown-length streams or accept interactive terminal input.

```sh
printf alice | identicon --stdin-bytes 5 -o alice.png
```

The command strips leading zeros from numeric IDs. With the same namespace,
`identicon 0042` and `identicon --seed 42` produce the same avatar. Use
`--seed 0042` to keep the zeros. Give account IDs and usernames separate
namespaces if they should produce different avatars.

```sh
identicon 42 --namespace app.accounts -o account.png
identicon --seed 42 --namespace app.names -o username.png
```

## Customise the image

The default image is 420 × 420 pixels with a light background. For a
denser grid on a dark background, try the following command.

```sh
identicon --seed alice --profile dense --theme dark --size 128 -o dense.png
```

| Option | Accepted values | Default |
| --- | --- | --- |
| `--profile` | `avatar`, `dense`, `blocks` or `classic` | `avatar` |
| `--min-pattern-bits` | Required pattern capacity, 0 to 512 | Off |
| `--symmetry` | `horizontal` (left to right), `vertical` (top to bottom) or `none` | `horizontal` |
| `--theme` | `light` or `dark` | `light` |
| `--size` | Square edge in pixels, up to 8,192 | `420` |
| `--thumbnail` | Fit the grid to a narrow, proportional border | Off |
| `--margin` | Minimum border on each side, in pixels | Scaled to fit |
| `--foreground` | Comma-separated RGB hex colours | Theme palette |
| `--background` | One RGB hex colour | Theme background |
| `--format` | `png`, `png-indexed` or `svg` | `png` |
| `--compression` | `fast` or `compact` for PNG output | `fast` |
| `--namespace` | UTF-8 text | Empty string |

### Pattern capacity

| Profile | Grid | Mirrored bits | Bits without symmetry |
| --- | ---: | ---: | ---: |
| `classic` | 5 × 5 | 15 | 25 |
| `avatar` | 15 × 15 | 120 | 225 |
| `blocks` | 25 × 25 | 125 | 225 |
| `dense` | 27 × 27 | 378 | 729 |

Builds after 0.2.0 add `blocks`, `classic` and `--min-pattern-bits`.
For a bold 5 × 5 silhouette with fine detail, use the following command.

```sh
identicon --seed alice --profile blocks --min-pattern-bits 120 --thumbnail --size 128 -o blocks.png
```

The check counts pattern bits before blank handling, excludes colour and
caps the result at the 512-bit digest length. If the chosen profile and
symmetry fall short, the command exits with status 2 before reading the
seed file or stdin. It leaves the profile and symmetry as selected.
A flat mirrored `classic` grid has just 32,767 nonempty shapes. Increasing
the image size cannot prevent repeats.

### Size and margins

The grid must fit inside the margins. For example, a 32-pixel image with
the dense profile allows at most two pixels of margin on each side.

At small image sizes, integer cell widths can leave a wider border than
requested. For a 32-pixel avatar with larger cells, set a one-pixel margin:

```sh
identicon --seed alice --size 32 --margin 1 -o small-avatar.png
```

In builds newer than 0.2.0, use `--thumbnail` to keep a narrow border
across a range of sizes. It rounds grid boundaries to whole pixels.
Cell widths and heights can differ by one pixel. Omit this flag when
you need uniform square cells. It cannot be combined with `--margin`.

At 32 pixels this gives the same result as the one-pixel margin above.

```sh
identicon --seed alice --size 32 --thumbnail -o thumbnail.png
```

A custom palette takes 1, 2, 4, 8, 16, 32 or 64 distinct foreground
colours. Every entry needs at least 3:1 contrast against the background.
Use `RRGGBB` or `#RRGGBB` and quote the leading `#` in a shell.

```sh
identicon --seed alice --foreground '#17365d,#722040' --background ffffff -o custom.png
```

## Write a file or pipe the result

`--format` selects the encoder regardless of the filename. Both PNG
formats decode to the same RGB pixels. Indexed PNG uses one bit per pixel.
For SVG, the default filename ends in `.svg`.

```sh
identicon --seed alice --format png-indexed --compression compact -o small.png
identicon --seed alice --format svg -o - > alice.svg
```

`-o FILE` and `--output FILE` name the destination. Use `-o -` for standard
output. The command refuses to write binary PNG data to an interactive
terminal.

Existing files are not overwritten by default, including files with
implicit names. Pass `--force` to replace an existing regular file.
The command stages the image in the destination directory and publishes
it only after encoding and flushing succeed. When using
`--seed-file`, choose a different output file. The command checks existing
regular files for aliases before writing. Keep the paths stable while it runs.

Use `--in-place` only when you need a direct write, such as writing through
a symlink. A direct write can truncate an existing file or leave a partial
image on failure. It cannot be combined with `--force`.

## Inspect an avatar

```sh
identicon --seed alice --info
```

`--info` prints the SHA3-512 digest, foreground colour and grid to standard
output. It skips image output unless you also supply a filename with `-o`.
It cannot share standard output with `-o -`. Combining `--in-place` and
`--info` requires a named output file.

For scripts, use `--info-json` instead of `--info`.

```sh
identicon --seed alice --info-json
```

The JSON object contains `schema_version` (currently `1`),
`identity_format`, `digest` (lowercase hexadecimal), `foreground` and
`background` (RGB hex strings with a `#` prefix), `edge` (pixels), and
`grid` (an array of rows using `#` and `.`). It has the same output-file
rules as `--info`. Consumers should check the schema version and tolerate
additional fields. When a named image is requested, metadata is emitted only
after the image has been successfully written. A subsequent stdout failure
can still leave the completed image on disk.

| Exit status | Meaning |
| ---: | --- |
| 0 | Success, including help and version output |
| 1 | Runtime or I/O failure |
| 2 | Invalid arguments or image settings |

Run `identicon --help` for the full option list.

## Privacy

Shell history and process listings can expose command-line arguments.
A public avatar or digest also lets someone test guesses for the seed.
Use opaque identifiers and never rely on an image to authenticate a user.

See the [Rust library](https://crates.io/crates/identicons), [V1 format](https://github.com/ekkolon/identicons/blob/main/docs/formats.md)
and [security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md).

## License

You may use this software under either the [MIT License](LICENSE-MIT)
or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

## Contributions

Unless you explicitly state otherwise, any contribution you intentionally
submit for inclusion in this project, as defined in the Apache License,
Version 2.0, is dual-licensed under the same terms, without additional
terms or conditions.
