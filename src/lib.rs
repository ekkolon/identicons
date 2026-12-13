//! Byte-exact re-implementation of GitHub's identicon generator.
//!
//! The algorithm was recovered black-box by diffing against
//! `https://github.com/identicons/<login>.png`; the output equals GitHub's **file bytes**.
//!
//! 1. **Seed**: the *decimal string of the numeric user id* (not the login).
//!    `digest = MD5(seed)`, viewed as 32 hex digits `d[0..32]`.
//! 2. **Grid** (5x5, mirrored left/right, 15 independent cells): digit `i` in `0..15`
//!    fills one cell iff it is **even**. `col = 2 - i / 5`, `row = i % 5`, mirrored to
//!    `4 - col`. (Digits 0..5 = centre column, 5..10 = middle, 10..15 = outer.)
//! 3. **Colour** (HSL → RGB): `hue = d[25..28] / 0xfff` (12 bit),
//!    `sat = 0.65 - byte14 / 255 * 0.20`, `lig = 0.75 - byte15 / 255 * 0.20`;
//!    channels are `floor(x * 255 + 0.5)`.
//! 4. **Pixels**: 420 x 420 RGB8, background `#f0f0f0`, 35 px margin, 70 px pitch. Each
//!    filled cell is an *inclusive* rectangle `[x0, x0 + 70] x [y0, y0 + 70]` (71 x 71 px),
//!    so neighbouring cells overlap by one pixel line, exactly like the original.
//! 5. **Encoding**: `IHDR` (8-bit truecolour, no interlace) + one `IDAT` + `IEND`;
//!    filter 0 on every scanline; zlib level 1. The deflate stream comes from a bit-exact
//!    port of zlib's level-1 compressor (module `deflate`).
//!
//! ```
//! use identicon::Identicon;
//!
//! let icon = Identicon::from_user_id(583_231); // @octocat
//! assert_eq!(icon.color(), [106, 221, 197]);
//! assert_eq!(icon.grid_ascii().lines().nth(1), Some(".###."));
//! assert_eq!(&icon.to_png()[..8], b"\x89PNG\r\n\x1a\n");
//! ```

#![forbid(unsafe_code)]

mod deflate;

use std::io::{self, Write};

use md5::{Digest, Md5};

/// Edge length of the generated image in pixels.
pub const IMAGE_SIZE: usize = 420;
/// Blank border around the grid in pixels.
pub const MARGIN: usize = 35;
/// Distance between two neighbouring cell origins in pixels.
pub const CELL_PITCH: usize = 70;
/// Number of cells per row / column.
pub const GRID: usize = 5;
/// Background colour (`#f0f0f0`).
pub const BACKGROUND: [u8; 3] = [0xf0; 3];

/// A fully resolved identicon: the 5x5 cell pattern plus its foreground colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identicon {
    digest: [u8; 16],
    /// One bitmask per grid row; bit `c` is column `c`. Always left/right symmetric.
    rows: [u8; GRID],
    color: [u8; 3],
}

impl Identicon {
    /// Identicon for a GitHub numeric user id (the canonical decimal string is hashed).
    #[must_use]
    pub fn from_user_id(id: u64) -> Self {
        let mut buf = [0u8; 20]; // u64::MAX has 20 digits
        let mut pos = buf.len();
        let mut n = id;
        loop {
            pos -= 1;
            buf[pos] = b'0' + digit(n % 10);
            n /= 10;
            if n == 0 {
                break;
            }
        }
        Self::from_seed(&buf[pos..])
    }

    /// Identicon for an arbitrary seed. GitHub itself only ever hashes user ids; this is
    /// the same pipeline applied to other input.
    #[must_use]
    pub fn from_seed(seed: &[u8]) -> Self {
        Self::from_digest(Md5::digest(seed).into())
    }

    /// Identicon from a precomputed MD5 digest.
    #[must_use]
    pub fn from_digest(digest: [u8; 16]) -> Self {
        let mut rows = [0u8; GRID];
        for i in 0..15 {
            // Hex digit `i` is the high nibble of byte i/2 for even i, else the low one.
            let nibble = if i % 2 == 0 {
                digest[i / 2] >> 4
            } else {
                digest[i / 2] & 0x0f
            };
            if nibble & 1 == 0 {
                let col = 2 - i / 5;
                rows[i % 5] |= (1 << col) | (1 << (4 - col));
            }
        }

        // Hex digits 25..28 (low nibble of byte 12 + byte 13) are the 12-bit hue.
        let hue12 = (u16::from(digest[12] & 0x0f) << 8) | u16::from(digest[13]);
        let hue = f64::from(hue12) / 4095.0;
        let sat = 0.65 - f64::from(digest[14]) / 255.0 * 0.2;
        let lig = 0.75 - f64::from(digest[15]) / 255.0 * 0.2;

        Self {
            digest,
            rows,
            color: hsl_to_rgb8(hue, sat, lig),
        }
    }

    /// The MD5 digest this identicon was derived from.
    #[must_use]
    pub fn digest(&self) -> [u8; 16] {
        self.digest
    }

    /// The MD5 digest as 32 lowercase hex digits.
    #[must_use]
    pub fn digest_hex(&self) -> String {
        hex(&self.digest)
    }

    /// Foreground colour as `[r, g, b]`.
    #[must_use]
    pub fn color(&self) -> [u8; 3] {
        self.color
    }

    /// Whether the cell at `(row, col)` is filled. Out-of-range cells are empty.
    #[must_use]
    pub fn is_filled(&self, row: usize, col: usize) -> bool {
        row < GRID && col < GRID && (self.rows[row] >> col) & 1 == 1
    }

    /// The grid as five lines of `#` (filled) and `.` (empty), newline terminated.
    #[must_use]
    pub fn grid_ascii(&self) -> String {
        let mut s = String::with_capacity(GRID * (GRID + 1));
        for row in 0..GRID {
            for col in 0..GRID {
                s.push(if self.is_filled(row, col) { '#' } else { '.' });
            }
            s.push('\n');
        }
        s
    }

    /// Renders the 420 x 420 image as tightly packed RGB8 (row-major, 529 200 bytes).
    #[must_use]
    pub fn render_rgb(&self) -> Vec<u8> {
        let mut img = BACKGROUND.repeat(IMAGE_SIZE * IMAGE_SIZE);
        // One cell scanline: 71 px (inclusive end coordinate) of foreground.
        let span = self.color.repeat(CELL_PITCH + 1);
        for row in 0..GRID {
            for col in 0..GRID {
                if !self.is_filled(row, col) {
                    continue;
                }
                let x0 = MARGIN + col * CELL_PITCH;
                let y0 = MARGIN + row * CELL_PITCH;
                // Max coordinate is 35 + 4 * 70 + 70 = 385 < 420: always in bounds.
                for y in y0..=y0 + CELL_PITCH {
                    let start = (y * IMAGE_SIZE + x0) * 3;
                    img[start..start + span.len()].copy_from_slice(&span);
                }
            }
        }
        img
    }

    /// The complete PNG file, byte-identical to what `github.com/identicons` serves.
    #[must_use]
    pub fn to_png(&self) -> Vec<u8> {
        let rgb = self.render_rgb();
        let stride = IMAGE_SIZE * 3;
        let mut raw = Vec::with_capacity(IMAGE_SIZE * (stride + 1));
        for row in rgb.chunks_exact(stride) {
            raw.push(0); // filter type 0 (None) on every scanline
            raw.extend_from_slice(row);
        }
        let idat = deflate::zlib_compress_level1(&raw);

        let size = u32::try_from(IMAGE_SIZE).unwrap_or(420).to_be_bytes();
        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&size);
        ihdr[4..8].copy_from_slice(&size);
        ihdr[8] = 8; // bit depth
        ihdr[9] = 2; // colour type: truecolour RGB (compression/filter/interlace stay 0)

        let mut png = Vec::with_capacity(idat.len() + 57);
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        push_chunk(&mut png, *b"IHDR", &ihdr);
        push_chunk(&mut png, *b"IDAT", &idat);
        push_chunk(&mut png, *b"IEND", &[]);
        png
    }

    /// Writes [`Self::to_png`] to `w`.
    ///
    /// # Errors
    /// Propagates I/O errors from `w`.
    pub fn write_png<W: Write>(&self, mut w: W) -> io::Result<()> {
        w.write_all(&self.to_png())
    }
}

fn push_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    // Payloads here are <= ~530 KB, far below the 2^31 PNG chunk limit.
    let len = u32::try_from(data.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let mut crc = Crc32::new();
    crc.update(&kind);
    crc.update(data);
    out.extend_from_slice(&crc.finish().to_be_bytes());
}

#[allow(clippy::cast_possible_truncation)] // n < 256
const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[n] = c;
        n += 1;
    }
    t
};

struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Self(!0)
    }
    #[allow(clippy::cast_possible_truncation)] // low byte on purpose
    fn update(&mut self, data: &[u8]) {
        for &b in data {
            self.0 = CRC_TABLE[usize::from((self.0 as u8) ^ b)] ^ (self.0 >> 8);
        }
    }
    fn finish(&self) -> u32 {
        !self.0
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}"); // writing to a String cannot fail
            s
        })
}

/// `n` is always `< 10` at the call site.
#[allow(clippy::cast_possible_truncation)]
fn digit(n: u64) -> u8 {
    (n % 10) as u8
}

/// HSL → RGB with the exact operation order of the original (`colorsys.hls_to_rgb` style),
/// then `floor(x * 255 + 0.5)` per channel. Inputs are in `0.0..=1.0`.
fn hsl_to_rgb8(hue: f64, sat: f64, lig: f64) -> [u8; 3] {
    const TWO_THIRD: f64 = 2.0 / 3.0;
    let m2 = if lig <= 0.5 {
        lig * (1.0 + sat)
    } else {
        lig + sat - lig * sat
    };
    let m1 = 2.0 * lig - m2;
    let channel = |h: f64| -> f64 {
        let h = h.rem_euclid(1.0);
        if h < 1.0 / 6.0 {
            m1 + (m2 - m1) * h * 6.0
        } else if h < 0.5 {
            m2
        } else if h < TWO_THIRD {
            m1 + (m2 - m1) * (TWO_THIRD - h) * 6.0
        } else {
            m1
        }
    };
    [
        to_u8(channel(hue + 1.0 / 3.0)),
        to_u8(channel(hue)),
        to_u8(channel(hue - 1.0 / 3.0)),
    ]
}

/// Round-half-up of a `0.0..=1.0` intensity to `0..=255`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_u8(x: f64) -> u8 {
    // `as` on floats saturates, and the value is within 0.0..=255.5 by construction.
    (x * 255.0 + 0.5).floor() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_seed_is_decimal_string() {
        let d = Identicon::from_user_id(1).digest(); // md5("1") = c4ca4238…849b
        assert_eq!((d[0], d[15]), (0xc4, 0x9b));
        assert_eq!(Identicon::from_user_id(1), Identicon::from_seed(b"1"));
        assert_eq!(Identicon::from_user_id(0), Identicon::from_seed(b"0"));
        assert_eq!(
            Identicon::from_user_id(u64::MAX),
            Identicon::from_seed(b"18446744073709551615")
        );
    }

    /// Vectors read straight off the real images served by github.com.
    #[test]
    fn reference_vectors() {
        let cases: [(u64, &str, [u8; 3]); 3] = [
            (1, ".###.\n..#..\n#####\n.###.\n#####\n", [212, 108, 129]),
            (2, "#####\n#####\n#...#\n..#..\n#...#\n", [185, 143, 222]),
            (
                583_231,
                ".....\n.###.\n.#.#.\n##.##\n.....\n",
                [106, 221, 197],
            ),
        ];
        for (id, grid, color) in cases {
            let icon = Identicon::from_user_id(id);
            assert_eq!(icon.grid_ascii(), grid, "grid of {id}");
            assert_eq!(icon.color(), color, "colour of {id}");
        }
    }

    #[test]
    fn always_mirrored() {
        for id in 0..2000 {
            let icon = Identicon::from_user_id(id);
            for r in 0..GRID {
                assert_eq!(icon.is_filled(r, 0), icon.is_filled(r, 4));
                assert_eq!(icon.is_filled(r, 1), icon.is_filled(r, 3));
            }
        }
    }

    #[test]
    fn render_has_expected_shape() {
        let icon = Identicon::from_user_id(583_231);
        let img = icon.render_rgb();
        assert_eq!(img.len(), IMAGE_SIZE * IMAGE_SIZE * 3);
        let px = |x: usize, y: usize| &img[(y * IMAGE_SIZE + x) * 3..][..3];
        assert_eq!(px(0, 0), &BACKGROUND);
        assert_eq!(px(105, 105), &icon.color()); // cell (1,1) origin
        assert_eq!(px(104, 105), &BACKGROUND);
        assert_eq!(px(175, 105), &icon.color()); // inclusive end: 105 + 70
    }

    #[test]
    fn crc32_check_value() {
        let mut c = Crc32::new();
        c.update(b"123456789");
        assert_eq!(c.finish(), 0xcbf4_3926);
    }

    #[test]
    fn no_rounding_ties_in_colour_space() {
        // Exhaustive audit over every reachable (hue, sat, lig): how close does any channel
        // come to a `.5` rounding tie? Far above f64 error => float-pipeline independent.
        // (Takes ~4 s in release; skipped in debug builds.)
        if cfg!(debug_assertions) {
            return;
        }
        let mut min_dist = f64::MAX;
        for hue12 in 0..4096u16 {
            let hue = f64::from(hue12) / 4095.0;
            for s in 0..=255u8 {
                let sat = 0.65 - f64::from(s) / 255.0 * 0.2;
                for l in 0..=255u8 {
                    let lig = 0.75 - f64::from(l) / 255.0 * 0.2;
                    let m2 = lig + sat - lig * sat; // lig >= 0.55 > 0.5
                    let m1 = 2.0 * lig - m2;
                    for h in [hue + 1.0 / 3.0, hue, hue - 1.0 / 3.0] {
                        let h = h.rem_euclid(1.0);
                        let c = if h < 1.0 / 6.0 {
                            m1 + (m2 - m1) * h * 6.0
                        } else if h < 0.5 {
                            m2
                        } else if h < 2.0 / 3.0 {
                            m1 + (m2 - m1) * (2.0 / 3.0 - h) * 6.0
                        } else {
                            m1
                        };
                        min_dist = min_dist.min(((c * 255.0).fract() - 0.5).abs());
                    }
                }
            }
        }
        assert!(min_dist > 1e-9, "closest approach to a tie: {min_dist:e}");
    }
}
