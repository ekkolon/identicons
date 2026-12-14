# Maintainer guide

Use this guide to review changes to the library, CLI and V1 formats.
The [format specification](formats.md) defines the byte and pixel
contracts. The [security policy](../SECURITY.md) explains what callers
can rely on.

## Check a change

Run these commands from the repository root with stable Rust, Clippy,
rustfmt and Python 3.10 or later.

```sh
cargo fmt --all --check
cargo fmt --manifest-path fuzz/Cargo.toml --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked --all-features
cargo test --workspace --release --locked --all-features
cargo doc --workspace --all-features --no-deps --locked
python3 scripts/generate-palette.py --check
python3 scripts/generate-vectors.py --check
```

The [CI workflow](https://github.com/ekkolon/identicons/blob/main/.github/workflows/ci.yml) runs debug and release
tests on stable Rust on Linux, macOS and Windows. It also tests Rust
1.85.0 on Linux. On that toolchain it tests the library without default
features and tests all seven nonempty effective feature combinations.
The downstream job also tests fresh consumers of the packaged library on
Rust 1.85 and stable, without using the workspace lockfile.
CI treats rustdoc warnings as errors and lints the Markdown documentation.
It checks repository-relative links,
heading anchors and image references, executes the packaged README's Rust
quick start and checks the CLI's documented commands and JSON output.

| Change | Additional checks |
| --- | --- |
| Identity framing, decimal conversion or grid arithmetic | Run the [Lean checks and CLI comparison](https://github.com/ekkolon/identicons/blob/main/verification/README.md). |
| Palette or pattern generation | Run the [distribution and colour checks](#distribution-and-colour). Inspect both themes at native size. |
| Layout, RGB, PNG or SVG | Compare decoded pixels with the reference vectors. Run the [rendering benchmarks](#benchmarks). |
| CLI input or file handling | Check stream lengths, input aliases, output failures and the [documented examples](https://github.com/ekkolon/identicons/blob/main/cli/README.md). |
| Cargo features or dependencies | Review the [dependency graphs](#dependencies-and-portability) and test a fresh consumer at the minimum Rust version. |

The [extended workflow](https://github.com/ekkolon/identicons/blob/main/.github/workflows/extended.yml) runs weekly,
on changes to fuzz targets, and on manual dispatch. It runs the distribution test, two Miri tests
for hashing errors and raster bounds, and the `identity`, `render` and
`cli` fuzz targets for 90 seconds each. Rendering fuzzing checks an independent
pixel calculation, padding preservation and decoded PNG equivalence. The workflow pins the nightly
toolchain and cargo-fuzz version.

## Reviewing compatibility

Treat a change to an existing V1 digest, grid, palette entry or RGB8
checksum as a compatibility issue. Investigate it before regenerating
fixtures. Compression changes can alter PNG bytes without changing pixels.

### Identity

The [identity code](../src/identity.rs) uses SHA3-512 for both one-shot
and streaming input. The two length prefixes make the namespace and seed
separable even when either contains zero bytes. Applications still need to
encode any fields inside a seed. Numeric IDs deliberately share their
encoding with the corresponding decimal byte string.

An update longer than the remaining seed length must leave the hasher
unchanged. Finalisation consumes the hasher and rejects an incomplete
stream. Check both behaviours when changing the streaming API.

V1 uses the full 512-bit digest. SHA3-384, SHAKE256 and cSHAKE256 appear
in the benchmark for comparison. Requesting more bytes from SHAKE256
or cSHAKE256 leaves its sponge capacity unchanged. See [FIPS 202](https://doi.org/10.6028/NIST.FIPS.202)
and [SP 800-185](https://doi.org/10.6028/NIST.SP.800-185) for the primitive
definitions. Changing the hash or framing requires a new format identifier
and new vectors.

### Grid and rendering

The [pattern decoder](../src/visual.rs) reads up to 27 bits per row
through an eight-byte window. The last row of an unmirrored 27 × 27
grid starts at bit 702. Its window spans bytes 87 through 94 of the
96-byte buffer. Keep the tests for bits 511 and 512, where the decoder
crosses between hash blocks. The unit tests also cover each isolated
pattern bit, trailing padding and the empty grid.

The [reference generator](../scripts/generate-vectors.py) computes
digests with Python's `hashlib` and paints RGB8 pixels directly. It shares
the [palette generator](../scripts/generate-palette.py) with the Rust
tables. A change to that generator can affect both sides of the comparison,
so inspect the actual colours and their order.

### CLI file handling

[File input](https://github.com/ekkolon/identicons/blob/main/cli/src/seed.rs) uses the open file's length and an
8 KiB buffer. A length mismatch fails hashing. The check cannot detect
every same-length edit to a file during a read.

[Named output](https://github.com/ekkolon/identicons/blob/main/cli/src/output.rs) normally goes to a temporary file
beside its destination. Existing files require explicit `--force`
for staged replacement. Check that an encoding failure leaves an existing
file intact and that a concurrently created file at a previously absent
path survives. Replacements copy basic permissions. They can change file
ownership, break hard links and lose other metadata. Flushing does not
guarantee durability after power loss.

The input alias check runs before writing and cannot prevent concurrent
path changes. Direct writes with `--in-place` bypass staging.

## Dependencies and portability

The library and CLI use Rust 2024 and declare Rust 1.85 as the minimum.
Raising this minimum requires an explicit changelog entry and a minor
release (or a major release after 1.0 if the compatibility policy changes).
The library has no default features. Check the normal dependency graph
separately because building the workspace also enables the CLI's image
features.

```sh
cargo tree --locked -p identicons --no-default-features -e normal
cargo tree --locked -p identicons --all-features -e normal
cargo tree --locked -p identicons-cli -e normal
```

- The core depends directly on RustCrypto's `sha3`. Identity derivation,
  grid generation and caller-owned RGB8 or RGBA8 rendering need no heap allocation.
- The `png` feature enables `std` and the PNG encoder. SVG formatting works
  without `std` or `alloc`.
- Clap, `tempfile` and `same-file` belong to the CLI. The fuzz workspace
  has its own manifest and lockfile.
- The library and CLI forbid unsafe Rust in their own code. Review
  transitive dependencies separately, including target-specific code.

The library supports targets with at least 32-bit pointers. The downstream
job also links and executes a WebAssembly consumer without `std` or a global
allocator, exercising identity, RGB8, RGBA8, packed indexed output, ASCII
and SVG operations.

CI cross-compiles the library with SVG on Thumb, bare-metal RISC-V,
WebAssembly and AArch64 Linux using the minimum Rust version. Separate
jobs execute the library, identity and visual tests on WASI under Node.js
and big-endian s390x Linux under QEMU. Those jobs omit PNG and the CLI.

Use cargo-deny to check advisories, yanked versions, licences and sources
against [deny.toml](https://github.com/ekkolon/identicons/blob/main/deny.toml). Duplicate versions produce warnings.
Review them when updating either lockfile.

```sh
cargo deny --workspace --locked check
cargo deny --locked --manifest-path fuzz/Cargo.toml --config deny.toml check
```

A locked build tests one dependency resolution. Before raising a version
requirement, build a new Rust 1.85 consumer without the repository lockfile.
Check the default library first, then enable `png` and `svg` together.

## Distribution and colour

```sh
cargo test -p identicons --release --locked --test distribution -- --ignored --nocapture
python3 scripts/review-palette.py
cargo build --release --locked -p identicons-cli
python3 scripts/review-visual.py target/release/identicon
cargo run -p identicons --release --locked --features png --example contact_sheet
```

The [distribution test](../tests/distribution.rs) hashes integers 0 through
49,999 as four-byte big-endian seeds in the `distribution-v1` namespace.
Both profiles use horizontal symmetry and the light palette. Neither
sample contained a repeated grid or a repeated grid and colour pair.

| Measurement | `AvatarV1` | `DenseV1` |
| --- | ---: | ---: |
| Independent cells | 120 | 378 |
| Mean filled cells | 60.011 | 188.960 |
| Mean changed cells after flipping the seed's high bit | 60.041 | 189.050 |
| Mean changed cells between consecutive seeds | 59.987 | 189.058 |
| Smallest observed full-grid distance in the comparison window | 65 of 225 | 279 of 729 |

The means count each independent cell once. The last row counts all
displayed cells, including reflections. For the first 4,096 seeds the
test compares each grid with up to 64 preceding grids. The minimum
only covers those pairs and does not measure human recognition.

The visual review samples 256 fixed numeric identities per profile from the
CLI. It measures all-pairs binary-shape distances at 16–128 pixels for native
layouts and nearest-centre scaling from 420 pixels, with square and circular
clipping. The report includes duplicate shape pairs, empty shapes and nearest
neighbour distance quantiles. It does not model colour, antialiasing, device
rendering or human recognition. Native dense layouts below 27 pixels are
excluded because they cannot preserve every cell.

The first run found no duplicate or empty shapes across its 44 scenarios.
The 32-pixel native AvatarV1 layout nevertheless uses only a 15 × 15 pixel
cell area with the default scaled minimum margin of two pixels. Reducing
the minimum margin to one pixel makes room for 2 × 2 pixel cells and a
30 × 30 pixel cell area. Choose the smaller margin explicitly when a
large visual footprint matters more than a proportional border. This
preserves the V1 default layout and does not change the pattern or palette.
Use the [collision model](formats.md#collision-model) for exact-match
probabilities under its stated assumptions.

The palette generator samples 32 evenly spaced OKLCH hues at chroma
0.085 for each of two contrast targets per theme. It solves for lightness
and rounds the resulting sRGB channels to bytes. The targets are 3.3:1
and 4:1 on light, and 3.4:1 and 4:1 on dark.

| Theme | Measured contrast against background | Lowest simulated contrast |
| --- | --- | ---: |
| Light | 3.28:1 to 4.02:1 | 3.01:1 |
| Dark | 3.38:1 to 4.02:1 | 3.02:1 |

The [palette review](../scripts/review-palette.py) simulates protanopia,
deuteranopia and tritanopia at full severity using the
[Machado, Oliveira and Fernandes model](https://doi.org/10.1109/TVCG.2009.113).
Some foregrounds become very close to one another even when they retain
contrast against the background.

Inspect the images in `target/contact-sheets/` without rescaling them.
The avatar sheets start at 16 pixels. The dense sheets start at 32 because
the 27-cell grid cannot fit the 16- or 24-pixel samples. No human
recognition study has been conducted.

## Benchmarks

```sh
cargo bench -p identicons --locked --features png,svg --bench operations
```

For a host-qualified report with isolated process RSS and allocation counts
on Linux, install GNU time and Valgrind, then run:

```sh
python3 scripts/benchmark-report.py --output target/benchmark-report --allocations
```

The performance workflow runs this command on benchmark changes and manual
dispatch. Reports are retained as workflow artifacts for 30 days and identify
the commit, toolchain and host; process RSS and
Valgrind allocation counts include runtime and argument parsing overhead.
Compare identical operations on the same host and toolchain. Do not treat
shared-runner timing differences as definitive regressions.

For a controlled regression comparison, collect both reports on the same
physical machine with an explicit, non-sensitive machine label. Keep CPU
affinity, toolchain, build flags, power settings and background load stable.

```sh
python3 scripts/benchmark-report.py --output /tmp/identicons-candidate --machine-id lab-host
python3 scripts/compare-benchmarks.py /tmp/identicons-baseline /tmp/identicons-candidate
```

The comparison rejects mismatched recorded environments and missing baseline
operations. An optional `--max-regression-percent` fails the comparison if
any median exceeds the selected tolerance. It cannot verify that the label
identifies the same physical host or eliminate measurement noise. Repeat
unexpected results before treating them as regressions.

Append `-- --render-only` to skip hash comparisons or
`-- --compression-only` to measure only PNG compression. The
[benchmark](../benches/operations.rs) warms up each operation 100 times
and reports the median, minimum and maximum of five samples.

For example, the compression benchmark renders `alice` at 420 × 420
with the default configuration, reusing the output buffer. This run used
Rust 1.94.0 on a shared AMD EPYC 9V45 Linux x86-64 host.

| PNG format | Compression | Bytes | Median encode time |
| --- | --- | ---: | ---: |
| RGB8 | Fast | 19,531 | 84.5 µs |
| RGB8 | Compact | 1,779 | 879.5 µs |
| One-bit indexed | Fast | 2,060 | 15.3 µs |
| One-bit indexed | Compact | 407 | 178.1 µs |

File sizes depend on the input, layout and encoder version. At this edge
the encoder takes a 1,260-byte RGB8 scanline or a 53-byte indexed scanline
in addition to its internal buffers and any collected output. The harness
does not measure peak memory use. The collected PNG output grows through
fallible reservations; encoder-internal allocations are not covered by that
contract.

### Earlier optimisation measurements

Earlier development runs compared separate release binaries pinned to
one CPU in before, after, after, before order. These figures explain past
implementation choices. Use a fresh baseline for new changes.

| Operation | Before | After |
| --- | ---: | ---: |
| Iterate over avatar cells | 331 ns | 64 ns |
| Iterate over dense cells | 1,114 ns | 197 ns |
| Allocate and render a 420 px RGB8 avatar | 7.47 µs | 5.12 µs |
| Allocate and render a 420 px dense RGB8 image | 8.73 µs | 6.58 µs |
| Write a 64 px avatar SVG to a reused string | 3.49 µs | 1.99 µs |
| Write a 64 px dense SVG to a reused string | 10.20 µs | 6.13 µs |

Copying the first row of each band did not consistently help at small
sizes. The allocating renderer uses a separate path when the cell pitch
is one or two pixels. Include small sizes when changing that code.

## Release checklist

Independent cryptographic and API review remains open. Record the reviewer,
commit, formats, public API scope, findings and resolutions for each review.
Revisit the review if framing, defaults, visual mapping or public types
change.

From a clean release candidate, use current stable Cargo to check both
packages together.

```sh
cargo package --workspace --locked --all-features
python3 scripts/check-packages.py
bash scripts/check-consumer.sh
bash scripts/check-installed-cli.sh
python3 scripts/check-release-version.py
cargo publish --workspace --locked --dry-run --registry crates-io
```

Cargo uses a temporary registry to check both package archives together.
Verify that each archive contains `LICENSE-MIT` and `LICENSE-APACHE` and
that its manifest declares `MIT OR Apache-2.0`.

The manual release qualification workflow runs these package checks without
publishing. It requires Python 3.11 or later, Node.js, Rust 1.85 and stable, and the
`wasm32-unknown-unknown` target for Rust 1.85.
For a joint release, both package versions and the changelog must agree.
Record the successful CI and extended qualification runs for the exact release
commit, and configure a protected publication environment and crates.io
Trusted Publishing before enabling automated publication.

When releasing both packages, publish `identicons` first. Wait until the
new version appears on crates.io before publishing `identicons-cli`.
The package installation check installs the CLI from its archive and patches
only the library dependency to the extracted library archive. It cannot test
the registry lockfile before publication.

After both versions are available, run the read-only published package
qualification workflow from the released commit, or run:

```sh
bash scripts/check-registry.sh
```

This installs the exact CLI version with its lockfile on Rust 1.85 and stable,
builds fresh registry consumers, and checks the published digest and CLI
behavior. It does not publish or modify either crate.

### Prerelease publication

The first publication of a new crate requires a crates.io API token.
Publish only the intended prerelease from a clean, qualified commit.
The source archive becomes public regardless of repository visibility.

For subsequent prereleases, configure Trusted Publishing for each crate
using the repository `ekkolon/identicons`, workflow `publish.yml` and
environment `release`. Restrict that environment to release tags and
enable required reviewers when supported by the repository plan.

The [publication workflow](https://github.com/ekkolon/identicons/blob/main/.github/workflows/publish.yml)
is manual and defaults to qualification only. With publication enabled,
it requires a numbered prerelease tag matching both manifests, an ancestor
of `main`, and successful CI, extended and package qualification for the
same commit. The publishing job alone requests OIDC access. Cargo publishes
the workspace in dependency order; the registry qualification follows.
Stable versions are intentionally rejected by the publication preflight.

A failed upload may leave one crate published. Inspect the registry before
retrying; never overwrite or yank a published version merely to retry CI.
If only the CLI remains unpublished, publish that exact qualified package
with the intended library already available, or prepare a new prerelease.
