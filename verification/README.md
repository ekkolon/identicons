# Checking the V1 model

[Spec.lean](Spec.lean) contains 24 theorems about a handwritten model of
the [V1 format](../docs/formats.md). A separate test compares the model
with output from the Rust CLI. Run both checks when changing the format.

## Run the checks

Install Rust, Python 3.10 or later and [Elan](https://lean-lang.org/install/).
Elan provides Lake and selects Lean 4.19.0 from [lean-toolchain](lean-toolchain).
The Python driver uses only the standard library.

Start in the repository root in Bash. The script runs `lake build` before
it compares the two implementations.

```bash
(
  set -eo pipefail
  target_dir="${CARGO_TARGET_DIR:-target}"
  cargo build --locked -p identicons-cli --target-dir "$target_dir"
  binary="$(cd "$target_dir" && pwd)/debug/identicon"
  cd verification
  python3 compare.py "$binary"
  lake env lean -DwarningAsError=true Spec.lean | diff -u axioms.txt -
)
```

A successful run ends with `402 CLI/model comparisons passed` and no
output from `diff`. Lake may replay the axiom reports from a cached build.
The `info` lines list proof dependencies. Review any change to
[axioms.txt](axioms.txt) alongside the affected theorem and its proof.

If Bash cannot find `lake` after you install Elan on Linux or macOS,
add Elan's executables to the current shell's search path.

```sh
export PATH="${ELAN_HOME:-$HOME/.elan}/bin:$PATH"
```

The Python driver also checks Elan's bin directory directly. Run it from
`verification/` so it can find the model and the test vectors.

## What Lean proves

| Property | Scope |
| --- | --- |
| Field framing | An eight-byte big-endian prefix recovers the length of a field shorter than `2^64` bytes. Equal frames imply equal namespaces and seeds. |
| Numeric IDs | Decimal conversion round-trips, produces ASCII digits and uses at most 20 digits for a `u64`. Distinct numbers have distinct encodings. |
| Grid | Horizontal and vertical reflections agree across their centre lines. A row-major index recovers its row and column when the column is within the row. |
| Index bounds | Reduction modulo any positive palette size selects a valid entry. An eight-byte read fits in the 96-byte pattern buffer for row indices below 27 and row widths up to 27 bits. |
| Raster bounds | If the grid fits, a pixel within a cell lies within the image. Valid RGB8 offsets and packed byte indices stay in bounds. A full RGBA8 buffer at the maximum edge fits a signed 32-bit length. |
| Strided buffers | Active row bytes fit within the checked minimum buffer length. Adjacent active rows do not overlap when the stride is at least the row length. |

The framing model represents byte sequences as lists of natural numbers
and omits the common fixed prefix. The reflection theorem takes the bits
after blank-pattern handling. The proofs establish properties of these
definitions. They do not prove that the Rust code implements them, that
SHA3-512 is collision-free or that image encoders are correct.

## What the CLI comparison covers

[compare.py](compare.py) tests 61 numeric IDs on each profile, including
zero, values around powers of ten and the maximum `u64`. It uses the
`app.users` namespace, all three symmetry modes, the light palette for
even IDs and the dark palette for odd IDs. Additional cases use custom
palettes of every permitted smaller size.

1. [Compare.lean](Compare.lean) encodes the decimal ID and frames the two
   fields. Python adds the fixed prefix, hashes the frame with `hashlib`
   and checks the full digest against `identicon --info`.
2. Python derives pattern bits and a colour byte from the CLI digest.
   It handles the blank pattern before Lean maps the grid and computes
   the palette index.
3. Python looks up the foreground in the
   [V1 vectors](../tests/conformance-v1.json) and checks the colour and
   every row against the CLI output.

The comparison stops at the grid. The [Rust tests](../tests/visual.rs)
cover rendering and additional inputs. The
[decoder tests](../src/visual.rs) exercise individual bits, padding and
the blank pattern directly.
