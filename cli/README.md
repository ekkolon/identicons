# identicon

Generate deterministic, GitHub-inspired avatars from numeric IDs, text or
files. A command-line tool powered by the
[`identicons`](https://crates.io/crates/identicons) Rust library. All generation
runs locally without network access.

[crates.io](https://crates.io/crates/identicons-cli) · [Library documentation](https://docs.rs/identicons)

## Installation

Requires Rust 1.85 or later.

```sh
cargo install identicons-cli --locked
```

## Quick start

```sh
identicon --seed alice -o alice.png
```

By default, the tool generates a 420 × 420 PNG with a mirrored 15 × 15 grid
and a light background.

## Input

Supply exactly one input source:

| Input | Example |
| --- | --- |
| Unsigned 64-bit numeric ID | `identicon 583231` |
| UTF-8 text | `identicon --seed alice` |
| Bytes from a regular file | `identicon --seed-file image.dat` |

File inputs are hashed incrementally. Numeric IDs are converted to canonical
decimal text. In a shared namespace, `identicon 42` and
`identicon --seed 42` produce the same image. Use distinct namespaces
when IDs and usernames belong to different systems.

```sh
identicon 42 --namespace app.users.id -o user.png
identicon --seed 42 --namespace app.users.name -o name.png
```

Without `-o`, the output is named `<ID>.png` for numeric IDs or `identicon.png`
for text and file inputs. SVG output uses the `.svg` extension instead.

## Customize the image

```sh
identicon --seed alice --namespace example.profiles \
  --profile dense --theme dark --size 128 -o alice.png
```

| Option | Values or behavior |
| --- | --- |
| `--profile` | `avatar` (15 × 15, default), `dense` (27 × 27) |
| `--symmetry` | `horizontal` (default), `vertical`, `none` |
| `--theme` | `light` (default), `dark` |
| `--size` | Square edge in pixels; default 420, maximum 8192 |
| `--margin` | Minimum margin in pixels; scaled by default |
| `--format` | `png` (default), `png-indexed`, `svg` |
| `--compression` | `fast` (default), `compact`; PNG only |
| `--foreground` | Comma-separated RGB hex palette |
| `--background` | RGB hex background |

Custom palettes require 1, 2, 4, 8, 16, 32 or 64 unique foreground colours,
each with at least 3:1 contrast against the background. Quote colours with
`#` when using a shell. The image must be large enough to fit every grid cell.

## Output and scripting

```sh
# Stream SVG to stdout
identicon --seed alice --format svg -o -

# Write a one-bit indexed PNG with compact compression
identicon --seed alice --format png-indexed --compression compact -o alice.png

# Inspect the full SHA3-512 digest, foreground colour and grid
identicon --seed alice --info
```

Use `-o FILE` to choose a destination. Named files are staged beside the
destination and published only after encoding succeeds. Use `--in-place` only
when direct output is intended, such as writing through a symlink.
Direct writes can leave a partial image if encoding fails. With
`--seed-file`, choose a different destination, including when using the
default filename. The CLI checks existing regular files for aliases
before writing. Keep the paths stable while the command runs.

`--info` writes no image unless a named output is also supplied. It cannot be
combined with `-o -`. Using `--in-place` with `--info` requires a named output. PNG output to an interactive terminal is refused;
redirect it or write to a file.

Exit codes: `0` success, `1` runtime or I/O error, `2` invalid usage.
Run `identicon --help` for the full argument reference.

## Security

Identicons are visual hints, not authentication. Compare the full identity
digest with a trusted reference when checking integrity. Public digests and
images do not conceal guessable inputs. Avoid passing secrets as seeds;
command-line arguments can also be exposed through shell history or process
inspection.

See the [V1 format specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md)
and [security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md).

## License

[MIT](LICENSE).
