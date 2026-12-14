# V1 mathematical model

Install [Elan](https://lean-lang.org/install/), stable Rust and Python 3.10
or later. Elan selects the Lean version in `lean-toolchain` and supplies Lake.
If your shell cannot find `lake` after installing Elan, run
`export PATH="${ELAN_HOME:-$HOME/.elan}/bin:$PATH"` on Linux or macOS.

Run from the repository root. The comparison script also builds the model
when invoked directly. It looks for Lake on PATH and then in Elan's bin
directory.

```sh
cargo build --locked -p identicons-cli
cd verification
lake build
lake env lean -DwarningAsError=true Spec.lean | diff -u axioms.txt -
python3 compare.py "${CARGO_TARGET_DIR:-../target}/debug/identicon"
```

The Lean kernel checks the statements in [Spec.lean](Spec.lean).
[axioms.txt](axioms.txt) records every reported dependency. Review changes
to this inventory alongside changes to the statements.

- Framing uses lists of natural numbers for byte values. Eight-byte
  big-endian lengths decode exactly for fields shorter than 2⁶⁴ bytes.
  Equal encodings imply equal namespace and seed. The constant prefix
  is common to both inputs and omitted. This does not imply hash uniqueness.
- Decimal conversion round-trips, is injective, emits ASCII digits and
  fits the 20-digit budget for unsigned 64-bit inputs.
- Horizontal reflection applies to arbitrary post-remapping bits.
  Independent row and column recovery assumes a column within the width.
  Other statements bound palette indices, row windows, cell extents and
  RGB offsets under their stated hypotheses.

The model is handwritten. No Rust extraction, hash proof, image encoder
verification or proof of compiled behaviour is implied. The differential
driver uses Python hashlib, the shipped palettes and the CLI's observed
digest to derive independent shape bits. It compares the digest against
the Lean-framed decimal ID and checks the full horizontal grid and colour
on both profiles. Other symmetry modes, padding and blank remapping are
covered separately in Rust. Keep the two forms of evidence distinct.
