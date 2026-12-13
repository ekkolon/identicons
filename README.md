# identicon

Deterministic, GitHub-inspired binary identicons, as a Rust library and CLI.
No network access, image storage, MD5 or custom compression implementation.

```console
identicon 583231
identicon --seed alice -o alice.png
identicon --seed alice --info
identicon --seed alice -o - > alice.png
```

A numeric ID is hashed as its canonical decimal representation.
The output is deliberately not compatible with GitHub's identicon generator.

## Library

```rust
use identicon::Identicon;

let icon = Identicon::from_seed(b"alice");
std::fs::write("alice.png", icon.to_png()?)?;
let digest = icon.digest(); // 32 bytes
let rgb = icon.render_rgb(); // 420 × 420 × 3 bytes
# Ok::<(), Box<dyn std::error::Error>>(())
```

The CLI and library require Rust 1.85 or later (edition 2024).
The runtime dependencies are the official `blake3` implementation, configured
for pure Rust builds, and `png`. This crate forbids unsafe code; dependencies
have their own safety policies.

## Visual format v1

The visual format is fixed and independent of PNG compression:

1. Derive a 32-byte digest with BLAKE3 derive-key mode, context
   `ekkolon identicon visual identity v1`, and the input bytes as material.
   Alternatively supply a 32-byte digest directly via `from_digest`.
2. Each of digest bytes 0–14 encodes one row of a 15 × 15 binary grid.
   For columns 0–7, bit c controls columns c and 14−c; bit 7 controls the
   centre. A completely empty grid maps to a single filled centre cell.
3. Select one of 64 distinct foreground colours using the low six bits of
   digest byte 15. The palette is generated in OKLCH with 32 equally spaced
   hues, chroma 0.085, and lightness solved numerically for sRGB relative
   luminance contrast targets 3.3:1 and 4.0:1 against #f0f0f0. Every colour
   is in gamut before quantization. RGB8 values are frozen in
   `src/palette.rs`; `scripts/generate-palette.py` reproduces them.
   The remaining digest bits are retained but not displayed.
4. Render 420 × 420 RGB8 pixels, background #f0f0f0, 30 px margins,
   non-overlapping 24 × 24 cells. Encode with the maintained PNG crate.
   The RGB pixels are the compatibility contract, not the compressed bytes.

## Collision model and security

The full BLAKE3 digest has 256 bits (approximately 128 bits of generic
classical collision resistance). The visual representation is lossy.
There are 120 independent pattern bits, or 2^120−1 nonempty shapes.
The all-zero input maps to the centre-only shape, giving that one shape
twice the ordinary probability. For uniform hash outputs, the probability
that two independent shapes coincide is 2^-120 + 2^-239. The probability
of any exact image collision is no greater than the shape-only union
bound n(n−1)/2 × (2^-120 + 2^-239), ignoring the additional colour diversity.
At one billion distinct seeds this is approximately 3.8 × 10^-19.
The 64 unique, equally probable colours contribute another six independent
bits, reducing the exact RGB image union bound by 64 to approximately
5.9 × 10^-21 at one billion seeds.

This is an accidental-collision estimate, not a guarantee or a
cryptographic authentication mechanism. An adversary can search for
shape collisions in roughly 2^60 evaluations in the idealized model;
perceptually similar images can be much easier to find. Never authenticate
a person, device, key or other identity by comparing identicons. Compare
the full authenticated identity instead. Use opaque IDs rather than
guessable personal data; deterministic hashing does not anonymize inputs.

## Development

```sh
python3 scripts/generate-palette.py --check
cargo +1.85.0 generate-lockfile
cargo test --locked
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
```

Tests cover canonical IDs, deterministic derivation, exact visual vectors,
symmetry, nonempty shapes, rendering bounds, 100,000 sampled shapes,
palette uniqueness, uniform selection and contrast bounds,
PNG round trips, writer failures and CLI behaviour.

## Migration from 0.1

Images and digest values change deliberately. Digest APIs now use
32 bytes instead of 16, and PNG encoding returns a Result.
There is no MD5 compatibility mode or live GitHub drift check.

## License

MIT
