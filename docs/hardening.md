# Engineering ledger

Baseline commit `5feda631c4137ee38dbcf0d40e2ecb15a3dc843f915d1e659a4742e977dc792b`
on `feat/collision-resistant-identicons`.

| Phase | Evidence |
| --- | --- |
| 0. Baseline | Original 23 release tests passed locally on Rust 1.85. The prior CI run passed on all platforms. The baseline built PNG unconditionally, allocated a full RGB raster, and regenerated its lock in CI. |
| 1. Identity | FIPS 202 SHA3-512, length-framed namespaces, full typed digests, independently frozen vectors and strict incremental length checks. |
| 2. Visual encoding | 15 × 15 and 27 × 27 formats, three symmetry modes and a specified statistical model that includes digest collisions and blank remapping. |
| 3. Colour | Frozen OKLCH-derived palettes, exhaustive gamut and contrast validation during generation, integer palette validation at runtime, and three simulated colour-vision deficiencies. |
| 4. Portability | Empty default feature set. Rust 1.85 release cross-builds for Thumb, bare-metal RISC-V, Wasm and Linux AArch64. |
| 5. Public API | Separate identity, immutable pattern, borrowed validated palette and checked layout. Only the current identity and visual formats are supported. |
| 6. Rendering | Caller-owned RGB8 rows or frames, streaming PNG, SVG via `fmt::Write`, and ASCII. Independent reference pixels and PNG/SVG equivalence checks. |
| 7. Dependencies | Fixed lockfile built at MSRV and a separate fresh MSRV consumer build with PNG and SVG output. Workspace and fuzz graphs checked with cargo-deny. |
| 8. Verification | Primitive KATs, Python-derived fixtures, sponge-block boundary and mutation checks, geometry/boundary invariants, distribution regression, fuzzing and targeted Miri. |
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
The exact byte frames, classical/quantum estimates, targeted collisions
and probability model are in [the format specification](formats.md).
Sources include [FIPS 202](https://doi.org/10.6028/NIST.FIPS.202),
[SP 800-185](https://doi.org/10.6028/NIST.SP.800-185) and the
[Brassard–Høyer–Tapp collision algorithm](https://arxiv.org/abs/quant-ph/9705002).

## Dependencies and MSRV

The native x86_64 core has eight direct and transitive dependency packages.
Other targets can add platform-specific CPU feature detection. The
core has no host tools or allocation feature in its dependency graph.
The library all-features and workspace development graphs add the following groups.
The CLI is a separate `identicons-cli` package with Clap, tempfile and
same-file for input/output alias checks. These are not part of the library dependency graph.

| Group | Reviewed packages and role |
| --- | --- |
| Identity | RustCrypto `sha3`, `digest`, `crypto-common`, `keccak` and `sponge-cursor` provide the sponge, permutation and standard digest interfaces. `hybrid-array` and `typenum` provide fixed-size storage and type-level sizes. `cfg-if` handles platform selection. `cpufeatures` and `libc` enter the AArch64 Linux graph for target-specific detection. |
| PNG | Image-rs `png` wraps `fdeflate`, `flate2`, two upstream `miniz_oxide` versions and the locked alternative `zlib-rs`. Checksumming and format flags use `crc32fast`, `adler2`, `simd-adler32` and `bitflags`. The two miniz versions are upstream requirements. Default PNG support does not load a system compression library. |
| Development | RustCrypto `shake` and `cshake` are dev-only primitive comparisons. `libfuzzer-sys` and its build-time C++ toolchain are in a separate, unpublished fuzz workspace. |

All direct dependencies disable default features. Runtime source is
crates.io only. PNG stays outside the default graph. First-party library and CLI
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
the repository release profile, and `black_box`. The harness reports
the median and minimum/maximum of five samples after 100 untimed
operations. It covers seeds from empty to 1 MiB and both profiles at
32, 64, 128 and 420 px.

The digest and end-to-end avatar medians were 0.31 µs and 1.57 µs
for a 16-byte seed. Visual derivation from a precomputed identity
measured 1.22 µs with the default palette and 0.63 µs with one colour.

The rendering comparison used separate release binaries pinned to
one CPU, run in before–after–after–before order. Each column reports
the median of its two run medians.

| Operation | Before | V1 implementation |
| --- | ---: | ---: |
| Walk all avatar cells | 331 ns | 64 ns |
| Walk all dense cells | 1,114 ns | 197 ns |
| Avatar RGB8 into caller-owned buffer, 64 px | 605 ns | 527 ns |
| Avatar RGB8 into caller-owned buffer, 420 px | 6.06 µs | 5.67 µs |
| Dense RGB8 into caller-owned buffer, 420 px | 7.64 µs | 6.59 µs |
| Avatar PNG into a newly allocated buffer, 420 px | 88 µs | 79 µs |

The 420 px PNG samples overlapped across runs. Cell iteration and
the smaller RGB8 render showed more consistent improvements.

A one-entry palette always selects its only colour, so visual derivation
can skip the colour hash for that configuration.

At 420 px, PNG allocates a 1,260-byte RGB8 scanline or a 53-byte
indexed scanline in addition to encoder buffers and any collected output. Selecting
the encoder's fast compressor and Up filter reduces repeated-row work.
Core identity, pattern and caller-owned RGB paths allocate no heap
storage. On this host `IdentityDigest` is 64 bytes, `IdentityHasher`
216 and `Identicon` 184. These are type sizes. The benchmark does not
track process peak RSS, stack high-water marks or hardware counters.
Ordinary CI uses correctness and dependency checks.

## Performance and downstream API audit

| Finding | Resolution |
| --- | --- |
| PNG represented two colours with three bytes per pixel. | Add an opt-in one-bit indexed stream with identical decoded RGB. Existing RGB8 methods retain their encoder settings and output format. |
| Allocating RGB zeroed a full image and then overwrote it. | Reserve once, paint the first row in each band and append copies from the output buffer. Bands at most two rows tall use the simpler zero-filled buffer because small-image benchmarks did not consistently improve. |
| Downstream callers had to choose a margin and repeat digest assembly when setting up a configured avatar. | Add `Layout::for_profile` and `VisualConfig::derive`. Layout, row, buffer and palette errors now identify the failing values or entry. |
| CLI users could only produce the default visual. | Expose profile, symmetry, namespace, theme, explicit palette, dimensions and output format. Validate the final configuration before opening an output file. |

A/B rendering measurements used independent release binaries pinned to one CPU
and interleaved before–after–after–before. Allocating a 420 px RGB avatar went
from about 7.47 µs to 5.12 µs, and the dense profile from 8.73 µs to 6.58 µs.
A small-image regression with the first candidate motivated the short-band
branch. PNG comparisons below use the same release binary, geometry, and
reused output buffer. The batch includes sixteen distinct seeds.

| 420 px operation | RGB8 PNG | One-bit indexed PNG |
| --- | ---: | ---: |
| Encode default avatar | 76.0 µs | 16.0 µs |
| Encoded default avatar size | 19,959 B | 2,067 B |
| Encode dense avatar | 82.9 µs | 17.0 µs |
| Encoded dense avatar size | 27,035 B | 2,455 B |
| Encode a batch of sixteen avatars | 1.20 ms | 0.253 ms |

The decoded-pixel tests cover partial final bytes, margins and both
profiles. File sizes vary with the seed and layout. Encoding with the
indexed mode changes the PNG colour type. Readers that need an RGB8
buffer can expand the palette or keep using RGB8 encoding.

The audit keeps namespace, digest, palette and raster responsibilities
separate. Peak process RSS and target-specific hardware counters were
outside this benchmark.

### Follow-up audit

| Finding | Resolution |
| --- | --- |
| Opening the final path truncated an existing image before encoding. | Stage named output alongside its destination and publish after the encoder and buffered writer finish. Existing regular-file permissions are preserved. A file created concurrently at a previously absent path is kept. Direct writes to symlinks or special files require `--in-place`. |
| The CLI could only derive a digest from an argument. | `--seed-file` uses the length-framed V1 streaming hasher with an 8 KiB read buffer. Tests cover binary data crossing the buffer boundary and a nonempty namespace. |
| SVG formatted each coordinate through multiple writer calls and the CLI built an intermediate String. | Write each run as one bounded decimal path command. The CLI streams that same formatter directly to the output writer. The formatter and direct SVG writer produce identical text. |
| PNG had only a latency-oriented compression policy. | Add a compact policy for stored images. Both policies decode to the same V1 RGB pixels and the fast policy retains the previous byte stream. |

Using a reusable string, the pinned A/B runs reduced 64 px SVG encoding
from 3.49 µs to 1.99 µs for the default avatar and from 10.20 µs to
6.13 µs for dense V1. At 420 px the runs measured 3.42 to 2.63 µs and
10.34 to 8.47 µs, respectively. Separate release binaries were run in
before–after–after–before order on the same core.

| 420 px sample | Fast size | Compact size | Fast encode | Compact encode |
| --- | ---: | ---: | ---: | ---: |
| RGB8 PNG | 19,959 B | 1,813 B | 86 µs | 832 µs |
| One-bit indexed PNG | 2,067 B | 411 B | 17 µs | 201 µs |

Measurements use the same rendered sample and a reused output buffer.
Compact PNG trades latency for encoded size. The CLI-only `tempfile`
dependency provides staged replacement. The library graph with default
features disabled is unchanged. File replacement protects against
encoding failures and preserves basic permission bits. It does not
provide power-loss durability or preserve file ownership, hard links,
or all filesystem metadata.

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
60.071 of 120 and 188.989 of 378. Flipping one input bit changed an
average of 59.998 and 189.057 independent cells. The minimum visibly
weighted Hamming distance in the sampled comparison windows was
64/225 and 275/729 respectively. That proxy does not measure human
perception. The finite sample cannot establish security or replace the
analytical pair probabilities.

## Reproducing qualification

```sh
cargo test --workspace --locked --all-features
cargo test --workspace --release --locked --all-features
cargo test -p identicons --release --locked --test distribution -- --ignored --nocapture
cargo bench -p identicons --locked --features png,svg --bench operations
cargo bench -p identicons --locked --features png,svg --bench operations -- --render-only
cargo bench -p identicons --locked --features png,svg --bench operations -- --compression-only
cargo run -p identicons --release --locked --features png --example contact_sheet
python3 scripts/review-palette.py
cargo deny --workspace --locked check
cargo deny --locked --manifest-path fuzz/Cargo.toml --config deny.toml check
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

## V1 implementation review

The identity and visual preimages have distinct domain bytes after the
shared magic and version bytes. Identity uses 1, shape uses 2 and colour
uses 3. Within the identity domain, both variable fields have a fixed
eight-byte length prefix. Reading the namespace length determines the
start of the seed length, which determines the end of the frame. Two
different byte pairs therefore cannot encode the same frame. This
property says nothing about whether their hashes collide. Two application
values can still map to the same byte pair before framing. Numeric IDs
deliberately use their decimal representation.

Both streaming and one-shot derivation initialize the same SHA3-512 state.
The streaming path checks the remaining length before updating the state
and consumes the hasher on finalization. Neither path normalizes text,
performs key management or authenticates the input. Preserve the format
identifier with stored digests. A future framing or algorithm change
requires a new identifier and new vectors.

Grid capacity and decoding use the same dimensions. The decoder takes
at most 27 bits per row. The largest starting offset is 702 bits for the
last row of an unmirrored 27 × 27 pattern. Its eight-byte window starts
at byte 87 and ends at byte 94 in the 96-byte buffer. The unit test
checks every isolated bit position, trailing padding and the blank case
against a coordinate-based reference. This includes positions 511 and
512 across the two pattern blocks. These finite checks complement the
independently generated pixel vectors. They do not prove Rust equivalence.

The [Lean model](../verification/README.md) checks field framing, decimal
conversion, symmetry and arithmetic bounds. CI checks the axiom inventory
and compares sampled CLI output with that model.

The portable CI job runs the library, identity and visual tests under
WASI and big-endian s390x Linux. The CLI and PNG tests run on the native
matrix. Keep the compact fixtures and JSON synchronized with
`python3 scripts/generate-vectors.py --check`. Treat any change to an
existing V1 digest or RGB checksum as a compatibility review event.
PNG compression bytes may vary.

## Release status

Run these commands from a clean release candidate on current stable Cargo.

```sh
cargo package --workspace --locked --all-features
cargo publish --workspace --locked --dry-run
```

Workspace packaging verifies the CLI against the packaged library through
Cargo's temporary registry. A CLI-only dry run before the dependency is
available on crates.io cannot do this. Check archive contents and the
resolved library version. Publish `identicons` first, then `identicons-cli`.
The installed executable is `identicon`.

The unreleased V1 formats use the `identicons` domain prefix. Earlier
pre-release fixtures are superseded. No compatibility mode is provided.

Independent cryptographic and API sign-off remains open. Record the
reviewer, exact commit, reviewed formats, public API scope, findings and
their disposition before freezing V1. Recheck any subsequent change to
framing, defaults, format mapping or exported types against that review.
