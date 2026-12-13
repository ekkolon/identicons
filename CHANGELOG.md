# Changelog

## 0.1.0

- Initial release: byte-exact re-implementation of GitHub's identicon generator
  (library + CLI). Output equals the files served by `github.com/identicons/<login>.png`
  (verified on 579 live files), including the PNG/zlib byte stream (bit-exact safe-Rust
  port of zlib level 1, additionally verified against zlib on all 32 768 possible grids).
