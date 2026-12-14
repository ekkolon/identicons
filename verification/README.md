# V1 mathematical model

Run from the repository root with the pinned Lean toolchain, stable Rust
and Python 3.10 or later.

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
