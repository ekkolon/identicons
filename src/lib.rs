//! Deterministic GitHub-inspired binary identicons.
//!
//! Visual format v1 uses a domain-separated BLAKE3 digest, a mirrored
//! 15 × 15 binary grid and a single foreground colour.
//! Identicons are lossy visual hints, not cryptographic identity proofs.

#![forbid(unsafe_code)]

use std::io::Write;

mod identity;
mod palette;

#[doc(inline)]
pub use identity::{IdentityDigest, IdentityHasher, ParseIdentityError, SeedLengthError};

/// Stable domain for version 1 seed derivation.
pub const DOMAIN: &str = "ekkolon identicon visual identity v1";
/// Edge length of the image, in pixels.
pub const IMAGE_SIZE: usize = 420;

// PNG dimensions are u32; enforce the conversion's range at compile time.
#[allow(clippy::cast_possible_truncation)]
const PNG_SIZE: u32 = {
    assert!(IMAGE_SIZE <= u32::MAX as usize);
    IMAGE_SIZE as u32
};
/// Number of cells per row and column.
pub const GRID: usize = 15;
/// Blank border around the grid, in pixels.
pub const MARGIN: usize = 30;
/// Width and height of a cell, in pixels.
pub const CELL_PITCH: usize = 24;
/// Number of independently encoded binary cells.
pub const PATTERN_BITS: usize = GRID * GRID.div_ceil(2);
/// Background colour.
pub const BACKGROUND: [u8; 3] = [0xf0; 3];

/// A resolved version 1 visual identity.
///
/// Equality includes the full digest, not just the rendered image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identicon {
    digest: [u8; 32],
    rows: [u16; GRID],
    color: [u8; 3],
}

impl Identicon {
    /// Hash the canonical decimal representation of an unsigned numeric ID.
    #[must_use]
    pub fn from_user_id(id: u64) -> Self {
        Self::from_seed(id.to_string().as_bytes())
    }

    /// Derive a version 1 identity from arbitrary bytes.
    ///
    /// This is a public deterministic hash, not a password hash or a means
    /// of hiding guessable identifiers.
    #[must_use]
    pub fn from_seed(seed: &[u8]) -> Self {
        Self::from_digest(blake3::derive_key(DOMAIN, seed))
    }

    /// Render a precomputed 256-bit digest in the version 1 visual format.
    ///
    /// Each of the first 15 bytes supplies eight independent bits for one row.
    /// Bit zero controls the outermost pair; bit seven controls the centre.
    /// An entirely empty pattern maps to a single filled centre cell.
    #[must_use]
    pub fn from_digest(digest: [u8; 32]) -> Self {
        let mut rows = [0_u16; GRID];
        for (row, &byte) in rows.iter_mut().zip(&digest[..GRID]) {
            for col in 0..GRID.div_ceil(2) {
                if byte & (1 << col) != 0 {
                    *row |= (1 << col) | (1 << (GRID - 1 - col));
                }
            }
        }
        if rows.iter().all(|&row| row == 0) {
            rows[GRID / 2] = 1 << (GRID / 2);
        }

        Self {
            digest,
            rows,
            color: foreground(&digest),
        }
    }

    /// The full, untruncated identity digest.
    #[must_use]
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }

    /// The full digest as 64 lowercase hexadecimal digits.
    #[must_use]
    pub fn digest_hex(&self) -> String {
        blake3::Hash::from_bytes(self.digest).to_hex().to_string()
    }

    /// Foreground colour as RGB8.
    #[must_use]
    pub fn color(&self) -> [u8; 3] {
        self.color
    }

    /// Whether a cell is filled. Out-of-range cells are empty.
    #[must_use]
    pub fn is_filled(&self, row: usize, col: usize) -> bool {
        row < GRID && col < GRID && (self.rows[row] >> col) & 1 == 1
    }

    /// The grid as newline-terminated rows of '#' and '.' characters.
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

    /// Render tightly packed RGB8 pixels in row-major order.
    #[must_use]
    pub fn render_rgb(&self) -> Vec<u8> {
        let mut img = BACKGROUND.repeat(IMAGE_SIZE * IMAGE_SIZE);
        let span = self.color.repeat(CELL_PITCH);
        for row in 0..GRID {
            for col in 0..GRID {
                if !self.is_filled(row, col) {
                    continue;
                }
                let x = MARGIN + col * CELL_PITCH;
                let y = MARGIN + row * CELL_PITCH;
                for line in y..y + CELL_PITCH {
                    let start = (line * IMAGE_SIZE + x) * 3;
                    img[start..start + span.len()].copy_from_slice(&span);
                }
            }
        }
        img
    }

    /// Encode the image as an RGB8 PNG. Pixel stability is part of the visual
    /// format; compressed bytes may change with the encoder version.
    ///
    /// # Errors
    ///
    /// Returns PNG encoding errors.
    pub fn to_png(&self) -> Result<Vec<u8>, png::EncodingError> {
        let mut out = Vec::new();
        self.write_png(&mut out)?;
        Ok(out)
    }

    /// Write an RGB8 PNG to the supplied writer.
    ///
    /// # Errors
    ///
    /// Returns PNG encoding or writer errors.
    pub fn write_png<W: Write>(&self, w: W) -> Result<(), png::EncodingError> {
        let mut encoder = png::Encoder::new(w, PNG_SIZE, PNG_SIZE);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.render_rgb())?;
        writer.finish()
    }
}

// Six independent digest bits select one of 64 distinct, quantized OKLCH
// colours. The integer lookup freezes the rendered RGB across architectures.
fn foreground(digest: &[u8; 32]) -> [u8; 3] {
    palette::COLORS[usize::from(digest[15] & 0x3f)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn canonical_numeric_ids() {
        for id in [0, 1, 583_231, u64::MAX] {
            assert_eq!(
                Identicon::from_user_id(id),
                Identicon::from_seed(id.to_string().as_bytes())
            );
        }
    }

    #[test]
    fn digest_derivation_and_hex() {
        let icon = Identicon::from_seed(b"alice");
        assert_eq!(icon.digest(), blake3::derive_key(DOMAIN, b"alice"));
        assert_eq!(icon.digest_hex().len(), 64);
        assert_ne!(icon.digest(), Identicon::from_seed(b"Alice").digest());
    }

    #[test]
    fn fixed_visual_vector() {
        let mut digest = [0; 32];
        digest[0] = 0x81;
        digest[14] = 0x02;
        let icon = Identicon::from_digest(digest);
        assert_eq!(icon.color(), [178, 113, 133]);
        assert_eq!(icon.grid_ascii().lines().next(), Some("#......#......#"));
        assert_eq!(icon.grid_ascii().lines().last(), Some(".#...........#."));
        assert_eq!(icon.digest(), digest);
        assert_eq!(icon.rows.iter().map(|r| r.count_ones()).sum::<u32>(), 5);
    }

    #[test]
    fn empty_pattern_is_not_blank() {
        let icon = Identicon::from_digest([0; 32]);
        assert!(icon.is_filled(GRID / 2, GRID / 2));
        assert_eq!(icon.rows.iter().map(|r| r.count_ones()).sum::<u32>(), 1);
    }

    #[test]
    fn mirrored_and_nonempty() {
        for id in 0..2000 {
            let icon = Identicon::from_user_id(id);
            assert!(icon.rows.iter().any(|&r| r != 0));
            for r in 0..GRID {
                for c in 0..GRID {
                    assert_eq!(icon.is_filled(r, c), icon.is_filled(r, GRID - 1 - c));
                }
            }
            assert!(!icon.is_filled(GRID, 0));
            assert!(!icon.is_filled(0, usize::MAX));
            assert_ne!(icon.color(), BACKGROUND);
        }
    }

    #[test]
    fn sample_has_no_duplicate_shapes() {
        let mut seen = HashSet::with_capacity(100_000);
        for id in 0..100_000 {
            assert!(seen.insert(Identicon::from_user_id(id).rows));
        }
    }

    #[test]
    fn palette_is_unique_balanced_and_has_bounded_contrast() {
        fn luminance(rgb: [u8; 3]) -> f64 {
            let [r, g, b] = rgb.map(|channel| {
                let v = f64::from(channel) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }

        let mut counts = std::collections::HashMap::new();
        for byte in 0..=u8::MAX {
            let mut digest = [0; 32];
            digest[15] = byte;
            let color = Identicon::from_digest(digest).color();
            let contrast = (luminance(BACKGROUND) + 0.05) / (luminance(color) + 0.05);
            assert!((3.25..=4.05).contains(&contrast), "{color:?}: {contrast}");
            *counts.entry(color).or_insert(0_u32) += 1;
        }
        assert_eq!(counts.len(), 64);
        assert!(counts.values().all(|&count| count == 4));
    }

    #[test]
    fn changing_colour_does_not_change_pattern() {
        let a = Identicon::from_digest([0x55; 32]);
        let mut digest = a.digest();
        digest[15] ^= 1;
        let b = Identicon::from_digest(digest);
        assert_eq!(a.rows, b.rows);
        assert_ne!(a.color(), b.color());
    }

    #[test]
    fn render_boundaries_and_cell_coverage() {
        assert_eq!(MARGIN * 2 + GRID * CELL_PITCH, IMAGE_SIZE);
        let icon = Identicon::from_digest([0xff; 32]);
        let img = icon.render_rgb();
        assert_eq!(img.len(), IMAGE_SIZE * IMAGE_SIZE * 3);
        for (i, pixel) in img.chunks_exact(3).enumerate() {
            let x = i % IMAGE_SIZE;
            let y = i / IMAGE_SIZE;
            let inside = (MARGIN..IMAGE_SIZE - MARGIN).contains(&x)
                && (MARGIN..IMAGE_SIZE - MARGIN).contains(&y);
            let expected = if inside { icon.color() } else { BACKGROUND };
            assert_eq!(pixel, expected.as_slice());
        }
    }
}
