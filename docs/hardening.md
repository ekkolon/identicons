# Engineering ledger

Baseline commit `5feda631c4137ee38dbcf0d40e2ecb15a3dc843f915d1e659a4742e977dc792b`
on `feat/collision-resistant-identicons`.

| Phase | Evidence |
| --- | --- |
| 0. Baseline | Original 23 release tests passed locally on Rust 1.85. The prior CI run passed on all platforms. The baseline always enabled BLAKE3's `std` feature, built PNG, allocated a full RGB raster, and regenerated its lock in CI. |
| 1. Identity | FIPS 202 SHA3-512, length-framed namespaces, full typed digests, independently frozen vectors and strict incremental length checks. |
| 2. Visual encoding | 15 × 15 and 27 × 27 formats, three symmetry modes and a specified statistical model that includes digest collisions and blank remapping. |
| 3. Colour | Frozen OKLCH-derived palettes, exhaustive gamut and contrast validation during generation, integer palette validation at runtime, and three simulated colour-vision deficiencies. |
| 4. Portability | Empty default feature set. Rust 1.85 release cross-builds for Thumb, bare-metal RISC-V, Wasm and Linux AArch64. |
| 5. Public API | Separate identity, immutable pattern, borrowed validated palette and checked layout. Explicit BLAKE3 and pixel compatibility through `legacy-v1`. |
| 6. Rendering | Caller-owned RGB8 rows or frames, streaming PNG, SVG via `fmt::Write`, and ASCII. Independent reference pixels and PNG/SVG equivalence checks. |
| 7. Dependencies | Fixed lockfile built at MSRV and a separate fresh MSRV consumer build with PNG, SVG and legacy output. Root and fuzz graphs checked with cargo-deny. |
| 8. Verification | Primitive KATs, Python-derived fixtures, old v1 pixel checksums, geometry/boundary invariants, distribution regression, fuzzing and targeted Miri. |
| 9. Performance | Benchmark groups, candidate primitive comparisons and measured PNG filter/compression improvements. |
| 10. Security | Resource bounds, argument parsing, writer failures, threat and compatibility docs, disclosure process, and dependency checks. Independent cryptographic review remains a release gate. |
| 11. Repository | SHA-256 Git checkout, immutable action pins, locked tests and package verification, docs.rs metadata, release migration notes, scheduled fuzz/Miri/statistics. |
| 12. Second pass | Reviewed fixed framing, truncation and comparison, collision edge cases, raster arithmetic, CVD contrast, dependency features, SemVer and failure propagation. Remaining limits below. |

## Primitive selection

SHA3-512 gives more generic quantum collision margin than SHA3-384,
which reaches approximately 128 bits in the idealized query model.
SHAKE256 and cSHAKE256 have a 512-bit sponge capacity and use a
different construction. Taking a longer output does not by itself
provide the same security bounds as SHA3-512 with capacity 1024.
BLAKE3 remains the fast baseline and legacy compatibility algorithm.
The exact byte frames, classical/quantum estimates, targeted collisions
and probability model are in [the format specification](formats.md).
Sources include [FIPS 202](https://doi.org/10.6028/NIST.FIPS.202),
[SP 800-185](https://doi.org/10.6028/NIST.SP.800-185) and the
[Brassard–Høyer–Tapp collision algorithm](https://arxiv.org/abs/quant-ph/9705002).

## Dependencies and MSRV

The native x86_64 core has eight direct and transitive dependency packages.
Other targets can add platform-specific CPU feature detection. The
core has no host tools or allocation feature in its dependency graph.
The all-features and development graphs add the following groups.

| Group | Reviewed packages and role |
| --- | --- |
| Identity | RustCrypto `sha3`, `digest`, `crypto-common`, `keccak` and `sponge-cursor` provide the sponge, permutation and standard digest interfaces. `hybrid-array` and `typenum` provide fixed-size storage and type-level sizes. `cfg-if` handles platform selection. `cpufeatures` and `libc` enter the AArch64 Linux graph for target-specific detection. |
| PNG | Image-rs `png` wraps `fdeflate`, `flate2`, two upstream `miniz_oxide` versions and the locked alternative `zlib-rs`. Checksumming and format flags use `crc32fast`, `adler2`, `simd-adler32` and `bitflags`. The two miniz versions are upstream requirements. Default PNG support does not load a system compression library. |
| Legacy | The official `blake3` implementation uses `arrayvec` and `constant_time_eq`. The latter uses `rustversion` for compilation. `cpufeatures` handles CPU checks. BLAKE3's `cc`, `find-msvc-tools` and `shlex` are build support, with the pure-Rust backend selected here. |
| Development | RustCrypto `shake` and `cshake` are dev-only primitive comparisons. `libfuzzer-sys` and its build-time C++ toolchain are in a separate, unpublished fuzz workspace. |

All direct dependencies disable default features. Runtime source is
crates.io only. The new core replaces the BLAKE3 build script and PNG
encoder from the original mandatory graph. First-party library and CLI
code forbid unsafe Rust. For example, upstream Keccak uses gated hardware
intrinsics, and the optional PNG graph includes optimized dependency code.
The policies in `deny.toml` check locked versions, advisories, yanks,
licenses and source registries. A successful scan is time-specific.
It reported the duplicate `miniz_oxide` entries as a warning. The
NCSA license allowance is restricted to the fuzz tool.

Keep Rust 1.85 and edition 2024 while the maintained dependency graph
supports them. Both the committed lockfile and a new consumer using
Cargo's MSRV-aware resolver selected `keccak` 0.2.2. Its 0.2.3 release
requires Rust 1.89. Preserve locked builds and repeat the fresh consumer
check when changing the toolchain or dependency requirements.

## Performance

Measurements use an AMD EPYC 9V45 Linux x86_64 executor, Rust 1.85.0,
the repository release profile, and `black_box`. The initial branch
benchmark measured approximately 262 ns for an empty seed including the
v1 pattern, 5.58 µs for allocating RGB and 935 µs for PNG at 420 px.

The current harness reports the median and minimum/maximum of five
samples after 100 untimed operations. It covers seeds from empty to
1 MiB and both profiles at 32, 64, 128 and 420 px. These are local
measurements and can shift with CPU contention.

| Operation | Measured median |
| --- | ---: |
| 16-byte raw BLAKE3 / SHA3-384 / SHA3-512 | 93 / 332 / 358 ns |
| 16-byte SHAKE256 / customized cSHAKE256, each yielding 64 bytes | 375 / 729 ns |
| 16-byte framed SHA3-512 | 367 ns |
| 16-byte end-to-end v1 / v2 avatar | 0.31 / 1.65 µs |
| Precomputed identity to default / dense visual | 1.37 / 1.57 µs |
| 420 px allocating RGB, v1 / v2 dense | 5.46 / 11.63 µs |
| 420 px caller-owned RGB, dense | 8.63 µs |
| 420 px allocating PNG, v1 / v2 avatar | 958 / 95 µs |
| Validate all 64 entries of the light palette | 0.90 µs |
| Generate 256 avatars into a reused buffer | 439 µs |

The original PNG path allocated a 529,200-byte image plus a 72-byte span.
The new code allocates one 1,260-byte scanline at 420 px in addition to
encoder-internal buffers and the encoded output if collected. Selecting
the encoder's fast compressor and Up filter reduces repeated-row work.
Core identity, pattern and caller-owned RGB paths allocate no heap
storage. On this host `IdentityDigest` is 64 bytes, `IdentityHasher`
216 and `Identicon` 184. These are type sizes, not peak memory or
complete stack measurements. PNG timings and RGB overhead depend on
layout and profile. RGB allocation and short-input end-to-end generation
are slower than the v1 specialized paths. This run did not measure
whole-process peak RSS, stack high-water marks or hardware counters.
No wall-clock timing gate runs in ordinary CI.

## Visual and statistical review

The contact sheets use native pixel sizes of 16, 24, 32, 48, 64, 128,
and 420 for the default avatar. Dense begins at 32 px in the sheet
because 16 and 24 cannot preserve a 27-cell grid. At 16 px the avatar
has a tight border and its silhouette is harder to read. At 32–64 px
the default's motifs are easier to distinguish. Dense is visibly busy
at 32 and 48 px, with cleaner edges at 64 px and above. An application
should keep the default avatar for small sizes. No human-subject
recognition study was conducted.

The generated light colours have OKLab lightness 0.555–0.624 and
standard contrast 3.28–4.02. Dark colours have lightness 0.521–0.583 and
contrast 3.38–4.02. Both RGB8 tables have OKLCH chroma about 0.084–0.086.
Full-severity simulations have minimum contrast of about 3.01 for
light and 3.02 for dark across the tested deficiencies. The minimum
pairwise OKLab distance falls from about 0.015 for unsimulated colours
to roughly 0.001–0.002 in the closest simulated pairs. Consequently
colour complements shape while carrying only an exact RGB statistical
guarantee. The simulations use [Machado, Oliveira and Fernandes' model](https://doi.org/10.1109/TVCG.2009.113).

The 50,000-seed deterministic sample per mirrored profile found no
exact shape or image duplicates. Average independent-cell density was
59.982 of 120 and 189.033 of 378. Flipping one input bit changed an
average of 60.002 and 189.058 independent cells. The minimum visibly
weighted Hamming distance in the sampled comparison windows was
66/225 and 281/729 respectively. That proxy does not measure human
perception. The finite sample cannot establish security or replace the
analytical pair probabilities.

## Reproducing qualification

```sh
cargo test --locked --all-features
cargo test --release --locked --all-features
cargo test --release --locked --test distribution -- --ignored --nocapture
cargo bench --locked --features png,svg,legacy-v1 --bench operations
cargo run --release --locked --features png --example contact_sheet
python3 scripts/review-palette.py
cargo deny --locked check
cargo +nightly-2026-12-13 fuzz run identity -- -seed=4711 -runs=25000 -max_len=1024
cargo +nightly-2026-12-13 fuzz run render -- -seed=4711 -runs=25000 -max_len=1024
cargo +nightly-2026-12-13 fuzz run cli -- -seed=4711 -runs=25000 -max_len=1024
```

All three fuzz targets ran 25,000 inputs each under AddressSanitizer.
Local LeakSanitizer could not use `ptrace` in the executor, so local
fuzz results exclude leak checks. Scheduled CI retains leak detection.
Miri covered digest length and parsing errors plus invalid raster
bounds. The regular and extended workflow files provide the exact
target and toolchain matrix.

## Release status

The v2 default is a compatibility break. Make the next release 0.3.0
or later according to SemVer. Existing callers can deliberately select
the v1 module, and v1 exact RGB fixtures were recorded from the original
branch. Public avatar equality, cryptographic equality and human
matching are different properties. Dense is an encoding option, not
an authentication factor. The independent cryptography and API review
required for the stated quality bar has yet to take place.
