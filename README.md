# identicon

Byte-exact, offline re-implementation of GitHub's identicon generator, as a library and a CLI.

```console
$ identicon 583231              # writes 583231.png (@octocat)
$ identicon 583231 -o -  > o.png
$ identicon 583231 --info
md5    b295bf8043975e176de44c2617751f8b
color  #6addc5
grid
.....
.###.
.#.#.
##.##
.....
```

`<USER_ID>` is the **numeric** GitHub id. GitHub hashes the id, not the login; find it with
`curl -sI https://github.com/<login>.png | grep -i '^location'` (the `/u/<id>` in the redirect).

The output is identical to the file `https://github.com/identicons/<login>.png` serves: not just
the pixels, the whole PNG byte stream.

## Library

```rust
let icon = identicon::Identicon::from_user_id(583_231);
std::fs::write("octocat.png", icon.to_png())?;
let rgb = icon.render_rgb(); // 420 * 420 * 3 raw bytes
```

No `unsafe` (`#![forbid(unsafe_code)]`); the only runtime dependency is `md-5`.

## The algorithm (recovered black-box)

1. `digest = MD5(decimal string of the user id)`, as 32 hex digits.
2. 5x5 grid, mirrored left/right. Hex digit `i` in `0..15` fills a cell iff it is **even**;
   `col = 2 - i/5`, `row = i%5`, mirrored to `4 - col`.
3. Colour: `hue = hex[25..28]/0xfff`, `sat = 0.65 - byte14/255*0.2`, `lig = 0.75 - byte15/255*0.2`,
   HSL→RGB, `floor(x*255 + 0.5)`.
4. 420x420 RGB8, background `#f0f0f0`, 35 px margin, 70 px pitch; every filled cell is an
   *inclusive* rectangle (71x71 px, neighbours overlap by one line).
5. PNG: `IHDR` + one `IDAT` + `IEND`, filter 0 on every row, **zlib level 1**. The deflate stream
   is produced by a bit-exact safe-Rust port of zlib's level-1 compressor (`src/deflate.rs`).

## Verification

| Check | Result |
| --- | --- |
| 579 live files from github.com (`tests/golden.tsv`, MD5 of whole files) | 0 differences |
| CLI output vs raw GitHub files, `cmp` | 0 / 579 differ |
| All 32 768 possible grids + 4 000 random digests vs zlib 1.3 (one-off, not in CI) | 36 768 / 36 768 byte-identical |
| Exhaustive colour audit (268 M colours): closest rounding tie | 7e-9 (f64 pipeline cannot differ) |
| Debug build with overflow checks, clippy pedantic `-D warnings` | clean |
| Weekly CI drift check against the live endpoint (`scripts/drift-check.sh`) | see Actions |

## Limits (deliberate)

* Offline: no login→id resolution (that is a GitHub server lookup).
* `--seed <TEXT>` hashes arbitrary text with the same pipeline; GitHub itself never does that.
* If GitHub changes the generator, the drift job fails; the golden file pins today's behaviour.
* `src/deflate.rs` is validated for this image family (RGB scanlines of this generator), not as a
  general-purpose zlib replacement.
* Verified on Rust 1.75 locally; CI covers stable (Linux/macOS/Windows) and MSRV 1.74.

## Exit codes

`0` success · `1` runtime/I-O error · `2` usage error. Errors go to stderr, data to stdout.

## License

MIT
