# Changelog

## Unreleased

- Validate profile and margin compatibility before reading input with
  `Layout::validate_for`. Reject image destinations that alias the seed file.
- Keep staged replacement files private on Unix until encoding succeeds.

- Add `IdentityDigest::FORMAT` and `IdentityDigest::from_user_id`. The library
  and CLI share one allocation-free decimal conversion.
- Expose typed error kinds for palette, layout, rendering and PNG failures.
- Publish V1 conformance vectors covering both profiles and all symmetry modes.

- Separate the `identicons` library from the Clap-based `identicons-cli`
  package. The executable is `identicon`; CLI dependencies are not library features.

- Derive a versioned SHA3-512 identity with explicit namespace and streaming
  support. Default avatars use visual V1. Identity and visual derivation
  use the `identicons` domain prefix.
- Add a 27 × 27 dense profile, configurable mirroring and validated RGB8
  palettes for light and dark backgrounds.
- Make the default library `no_std` and allocation-free. Enable optional output
  features explicitly. Install the CLI separately with `cargo install identicons-cli --locked`.
- Add checked raster layouts, caller-owned RGB8 buffers and scanlines, SVG
  output and streaming PNG encoding.

- Expose profile, symmetry, namespace, palette, theme, dimensions and output
  format in the CLI. Add profile-aware layouts and direct configured
  derivation to the library.
- Add opt-in streaming one-bit indexed PNG with the same decoded V1 pixels.

- Stream regular binary seed files through the V1 identity hasher.
- Stage named CLI files before publishing, with explicit direct output
  for symlinks or special files.
- Add a compact PNG compression option and faster, directly writable SVG.


## 0.1.0

- Initial release: byte-exact re-implementation of GitHub's identicon generator
  (library + CLI). Output equals the files served by `github.com/identicons/<login>.png`
  (verified on 579 live files), including the PNG/zlib byte stream (bit-exact safe-Rust
  port of zlib level 1, additionally verified against zlib on all 32 768 possible grids).
