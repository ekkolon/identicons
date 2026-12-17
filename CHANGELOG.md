# Changelog

## 0.2.1

### Features

- add block profiles, capacity checks and thumbnails (#9)

## 0.2.0

### Release and CI

- production-grade signed and recoverable releases (#6)

### Included prereleases

#### 0.2.0-alpha.1

Initial prerelease for package and publication qualification. The V1 format
is unchanged from the development branch; the public API is not yet frozen.

##### 0.2.0-alpha.1: Migrating from 0.1.0

- **Existing avatars change.** V1 derives a SHA3-512 digest from the
  namespace and seed, then uses it to generate the grid and foreground
  colour. There is no compatibility mode for the old GitHub output.
  Regenerate cached avatars if you want the new design. Keep the original
  images if you need to preserve their appearance.
- **The library and CLI are separate packages.** Depend on `identicons` in
  Rust. Install [`identicons-cli`](https://crates.io/crates/identicons-cli)
  for the `identicon` command.
- **The library has no default features.** Enable `png` for PNG encoding,
  `svg` for SVG output or `alloc` for owned RGB buffers and ASCII strings.
- **PNG compatibility is defined by pixels.** Compare decoded RGB values
  across encoder versions and compression settings. Earlier development
  fixtures that used a different domain prefix are obsolete.

##### 0.2.0-alpha.1: Licensing

The library and CLI are available under either the MIT License or the
Apache License, Version 2.0, at your option.

##### 0.2.0-alpha.1: Library

- Added `IdentityDigest` for one-shot hashing and `IdentityHasher` for
  streams of known length. Both accept a namespace. `IdentityDigest::FORMAT`
  identifies the digest format for storage.
- Added `AvatarV1` (15 × 15) and `DenseV1` (27 × 27), three symmetry
  settings, light and dark themes, and validated custom palettes.
- Added extensible visual and PNG configuration constructors, fluent visual
  configuration methods, and `Identicon::in_namespace`.
- Added `VisualConfig::derive` to generate an avatar directly from a
  namespace and seed with the selected visual settings.
- Added `Layout::for_profile` for scaled margins and `Layout::validate_for`
  to check a layout before reading the seed.
- Added rendering into caller-owned RGB8 and opaque RGBA8 buffers, including
  strided layouts and individual scanlines. Added allocation-free packed
  one-bit indexed rendering using the same bit order as PNG. Added
  SVG formatting and streaming PNG output. PNG supports RGB8 and one-bit
  indexed colour with fast or compact compression.
- Added `kind()` to streaming seed length, palette, layout, rendering and PNG errors.
- Expose explicit PNG encoding options on both the renderer and identicon.
  Declare sRGB metadata in encoded PNGs without changing decoded pixels.
- Collect PNG output with fallible buffer growth; encoder-internal
  allocations may still be infallible.

##### 0.2.0-alpha.1: Command line

- Added `--info-json` for versioned machine-readable avatar metadata.
- Added `--stdin-bytes` for exact-length binary streams from standard input.
- Added `--seed-file` for binary input and `--namespace` for separating
  identifiers. Numeric IDs use the same decimal conversion as the library.
- Added profile, symmetry, colour, size, margin, format and compression
  options.
- Named output refuses to overwrite an existing file unless `--force`
  or `--in-place` is supplied. Staged output uses a temporary file in
  the destination directory.
  On Unix, staged replacements stay private during encoding. Use
  `--in-place` to write directly.
- The CLI checks grid dimensions before reading the seed and rejects
  output paths that refer to the same existing regular file as the input.

##### 0.2.0-alpha.1: Verification

- Added [V1 test vectors](tests/conformance-v1.json) for both profiles and
  all three symmetry settings.
- CI runs selected tests on WASI and big-endian Linux, checks the
  [Lean model](https://github.com/ekkolon/identicons/blob/main/verification/README.md) and compares it with CLI output.
- Dependency checks include the library, CLI and separate fuzz workspace.

#### 0.2.0-alpha.2

Qualify automated publication through crates.io Trusted Publishing.
The library API, CLI behaviour and V1 format are unchanged from alpha.1.

## 0.2.0-alpha.2

Qualify automated publication through crates.io Trusted Publishing.
The library API, CLI behaviour and V1 format are unchanged from alpha.1.

## 0.2.0-alpha.1

Initial prerelease for package and publication qualification. The V1 format
is unchanged from the development branch; the public API is not yet frozen.

### Migrating from 0.1.0

- **Existing avatars change.** V1 derives a SHA3-512 digest from the
  namespace and seed, then uses it to generate the grid and foreground
  colour. There is no compatibility mode for the old GitHub output.
  Regenerate cached avatars if you want the new design. Keep the original
  images if you need to preserve their appearance.
- **The library and CLI are separate packages.** Depend on `identicons` in
  Rust. Install [`identicons-cli`](https://crates.io/crates/identicons-cli)
  for the `identicon` command.
- **The library has no default features.** Enable `png` for PNG encoding,
  `svg` for SVG output or `alloc` for owned RGB buffers and ASCII strings.
- **PNG compatibility is defined by pixels.** Compare decoded RGB values
  across encoder versions and compression settings. Earlier development
  fixtures that used a different domain prefix are obsolete.

### Licensing

The library and CLI are available under either the MIT License or the
Apache License, Version 2.0, at your option.

### Library

- Added `IdentityDigest` for one-shot hashing and `IdentityHasher` for
  streams of known length. Both accept a namespace. `IdentityDigest::FORMAT`
  identifies the digest format for storage.
- Added `AvatarV1` (15 × 15) and `DenseV1` (27 × 27), three symmetry
  settings, light and dark themes, and validated custom palettes.
- Added extensible visual and PNG configuration constructors, fluent visual
  configuration methods, and `Identicon::in_namespace`.
- Added `VisualConfig::derive` to generate an avatar directly from a
  namespace and seed with the selected visual settings.
- Added `Layout::for_profile` for scaled margins and `Layout::validate_for`
  to check a layout before reading the seed.
- Added rendering into caller-owned RGB8 and opaque RGBA8 buffers, including
  strided layouts and individual scanlines. Added allocation-free packed
  one-bit indexed rendering using the same bit order as PNG. Added
  SVG formatting and streaming PNG output. PNG supports RGB8 and one-bit
  indexed colour with fast or compact compression.
- Added `kind()` to streaming seed length, palette, layout, rendering and PNG errors.
- Expose explicit PNG encoding options on both the renderer and identicon.
  Declare sRGB metadata in encoded PNGs without changing decoded pixels.
- Collect PNG output with fallible buffer growth; encoder-internal
  allocations may still be infallible.

### Command line

- Added `--info-json` for versioned machine-readable avatar metadata.
- Added `--stdin-bytes` for exact-length binary streams from standard input.
- Added `--seed-file` for binary input and `--namespace` for separating
  identifiers. Numeric IDs use the same decimal conversion as the library.
- Added profile, symmetry, colour, size, margin, format and compression
  options.
- Named output refuses to overwrite an existing file unless `--force`
  or `--in-place` is supplied. Staged output uses a temporary file in
  the destination directory.
  On Unix, staged replacements stay private during encoding. Use
  `--in-place` to write directly.
- The CLI checks grid dimensions before reading the seed and rejects
  output paths that refer to the same existing regular file as the input.

### Verification

- Added [V1 test vectors](tests/conformance-v1.json) for both profiles and
  all three symmetry settings.
- CI runs selected tests on WASI and big-endian Linux, checks the
  [Lean model](https://github.com/ekkolon/identicons/blob/main/verification/README.md) and compares it with CLI output.
- Dependency checks include the library, CLI and separate fuzz workspace.

## 0.1.0

The original library and CLI reproduced GitHub's identicon generator,
including its PNG byte stream. The original release notes reported
comparisons against 579 images and compression checks across all 32,768
possible grids for that design.
