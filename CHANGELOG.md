# Changelog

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
