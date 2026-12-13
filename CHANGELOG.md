# Changelog

## Unreleased

- Derive a versioned SHA3-512 identity with explicit namespace and streaming
  support. Default avatars now use visual v2. Enable `legacy-v1` to preserve
  existing BLAKE3 digests and pixel output.
- Add a 27 × 27 dense profile, configurable mirroring and validated RGB8
  palettes for light and dark backgrounds.
- Make the default library `no_std` and allocation-free. Enable output and
  CLI features explicitly.
- Add checked raster layouts, caller-owned RGB8 buffers and scanlines, SVG
  output and streaming PNG encoding.


## 0.2.0 (unreleased)

- Use a mathematically generated, gamut-safe OKLCH palette with bounded contrast and uniform selection.
- Initialize SHA-256 repositories correctly in CI with checkout v6.0.3.

- Replace MD5 with domain-separated BLAKE3 and expand the mirrored binary grid to 15 × 15.
- Preserve the single-colour, muted GitHub-inspired aesthetic while preventing blank patterns.
- Use the maintained PNG encoder instead of custom compression; encoding is fallible.
- Declare Rust 1.85 MSRV and replace upstream drift tests with format and collision tests.
- Breaking: new visual format, 32-byte digests and fallible PNG output.

## 0.1.0

- Initial release: byte-exact re-implementation of GitHub's identicon generator
  (library + CLI). Output equals the files served by `github.com/identicons/<login>.png`
  (verified on 579 live files), including the PNG/zlib byte stream (bit-exact safe-Rust
  port of zlib level 1, additionally verified against zlib on all 32 768 possible grids).
