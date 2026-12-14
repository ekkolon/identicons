use core::{fmt, fmt::Write};

use sha3::{Digest, Sha3_512};

use crate::{IdentityDigest, palette};

const MAX_GRID: usize = 27;
const VISUAL_DOMAIN: &[u8] = b"identicons\0\x01\x01";

/// A versioned binary visual format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[repr(u8)]
pub enum VisualProfile {
    /// Visual format v1 with a 15 × 15 grid.
    #[default]
    AvatarV1 = 1,
    /// Visual format v1 with a 27 × 27 grid for larger display sizes.
    DenseV1 = 2,
}

impl VisualProfile {
    /// Number of cells per side.
    #[must_use]
    pub const fn grid(self) -> usize {
        match self {
            Self::AvatarV1 => 15,
            Self::DenseV1 => 27,
        }
    }
}

/// Which axis, if any, mirrors the pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[repr(u8)]
pub enum Symmetry {
    /// Mirror left to right across the centre column.
    #[default]
    Horizontal = 1,
    /// Mirror top to bottom across the centre row.
    Vertical = 2,
    /// Encode each cell independently.
    None = 3,
}

/// A validated foreground palette with a fixed background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette<'a> {
    colors: &'a [[u8; 3]],
    background: [u8; 3],
}

impl Palette<'static> {
    /// The frozen light-background palette included in visual format v1.
    pub const LIGHT: Self = Self {
        colors: &palette::COLORS,
        background: [240; 3],
    };

    /// The frozen dark-background palette included in visual format v1.
    pub const DARK: Self = Self {
        colors: &palette::DARK_COLORS,
        background: [24; 3],
    };
}

impl<'a> Palette<'a> {
    /// Borrow an ordered RGB8 palette and validate all entries.
    ///
    /// The background and all foregrounds are opaque sRGB. Foregrounds must
    /// be distinct and meet a minimum relative-luminance contrast of 3:1
    /// against the background, using the specified integer calculation.
    ///
    /// # Errors
    ///
    /// Returns an error if the palette length is not a power of two in 1–64,
    /// if entries repeat, or if an entry has insufficient contrast.
    pub fn new(colors: &'a [[u8; 3]], background: [u8; 3]) -> Result<Self, PaletteError> {
        if !colors.len().is_power_of_two() || colors.len() > 64 {
            return Err(PaletteError(PaletteErrorKind::Length));
        }
        let background_luminance = luminance(background);
        for (index, &color) in colors.iter().enumerate() {
            if colors[..index].contains(&color) {
                return Err(PaletteError(PaletteErrorKind::Duplicate(index + 1)));
            }
            let foreground_luminance = luminance(color);
            if foreground_luminance.max(background_luminance)
                < 3 * foreground_luminance.min(background_luminance)
            {
                return Err(PaletteError(PaletteErrorKind::Contrast(index + 1)));
            }
        }
        Ok(Self { colors, background })
    }

    /// Borrow the foreground entries in selection order.
    #[must_use]
    pub const fn colors(self) -> &'a [[u8; 3]] {
        self.colors
    }

    /// Get the opaque RGB8 background.
    #[must_use]
    pub const fn background(self) -> [u8; 3] {
        self.background
    }
}

fn luminance(rgb: [u8; 3]) -> u64 {
    let [r, g, b] = rgb.map(|channel| u64::from(palette::LINEAR_SRGB[usize::from(channel)]));
    2126 * r + 7152 * g + 722 * b + 500_000_000
}

/// The reason for a [`PaletteError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PaletteErrorKind {
    /// The length is outside 1–64 or is not a power of two.
    Length,
    /// The one-based entry repeats an earlier foreground.
    Duplicate(usize),
    /// The one-based entry has insufficient contrast.
    Contrast(usize),
}

impl PaletteError {
    /// Inspect the failure without parsing its display text.
    #[must_use]
    pub const fn kind(&self) -> PaletteErrorKind {
        self.0
    }
}

/// A palette violates the length, uniqueness or contrast contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteError(PaletteErrorKind);

impl fmt::Display for PaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            PaletteErrorKind::Length => {
                f.write_str("palette length must be a power of two from 1 through 64")
            }
            PaletteErrorKind::Duplicate(entry) => {
                write!(
                    f,
                    "foreground entry {entry} duplicates an earlier palette entry"
                )
            }
            PaletteErrorKind::Contrast(entry) => write!(
                f,
                "foreground entry {entry} has contrast below 3:1 against the background"
            ),
        }
    }
}

impl core::error::Error for PaletteError {}

/// Visual settings applied to an identity without altering its digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VisualConfig<'a> {
    /// A named, versioned grid format.
    pub profile: VisualProfile,
    /// Mirroring for the pattern.
    pub symmetry: Symmetry,
    /// An ordered and validated RGB8 palette.
    pub palette: Palette<'a>,
}

impl Default for VisualConfig<'_> {
    fn default() -> Self {
        Self {
            profile: VisualProfile::AvatarV1,
            symmetry: Symmetry::Horizontal,
            palette: Palette::LIGHT,
        }
    }
}

impl<'a> VisualConfig<'a> {
    /// Select a profile, symmetry and validated palette.
    #[must_use]
    pub const fn new(profile: VisualProfile, symmetry: Symmetry, palette: Palette<'a>) -> Self {
        Self {
            profile,
            symmetry,
            palette,
        }
    }

    /// Select a different visual profile.
    #[must_use]
    pub const fn with_profile(mut self, profile: VisualProfile) -> Self {
        self.profile = profile;
        self
    }

    /// Select a different symmetry.
    #[must_use]
    pub const fn with_symmetry(mut self, symmetry: Symmetry) -> Self {
        self.symmetry = symmetry;
        self
    }

    /// Select a different validated palette.
    #[must_use]
    pub const fn with_palette<'b>(self, palette: Palette<'b>) -> VisualConfig<'b> {
        VisualConfig::new(self.profile, self.symmetry, palette)
    }

    /// Derive an identity and its visual using this configuration.
    ///
    /// Pass an empty namespace to use the same identity domain as
    /// [`Identicon::from_seed`].
    #[must_use]
    pub fn derive(self, namespace: &[u8], seed: &[u8]) -> Identicon {
        Identicon::with_config(IdentityDigest::in_namespace(namespace, seed), self)
    }

    /// Return the independent pattern and colour capacity before blank remapping.
    #[must_use]
    pub const fn capacity(self) -> VisualCapacity {
        let (height, width) = self.encoded_dimensions();
        VisualCapacity {
            pattern_bits: height * width,
            colors: self.palette.colors.len(),
        }
    }

    const fn encoded_dimensions(self) -> (usize, usize) {
        let grid = self.profile.grid();
        let half = grid.div_ceil(2);
        match self.symmetry {
            Symmetry::Horizontal => (grid, half),
            Symmetry::Vertical => (half, grid),
            Symmetry::None => (grid, grid),
        }
    }
}

/// The nominal encoding capacity of a fixed profile, symmetry and palette.
///
/// Blank remapping makes the centre-only pattern more probable. The
/// 512-bit digest limits the number of reachable outputs, even if a
/// configuration can encode more bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VisualCapacity {
    /// Independent pattern bits before the single blank remapping.
    pub pattern_bits: usize,
    /// Count of equally likely foreground entries.
    pub colors: usize,
}

/// A compact immutable binary grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pattern {
    profile: VisualProfile,
    rows: [u32; MAX_GRID],
}

impl Pattern {
    /// Number of cells per side.
    #[must_use]
    pub const fn grid(&self) -> usize {
        self.profile.grid()
    }

    /// Borrow packed rows, with bit zero representing the leftmost cell.
    #[must_use]
    pub fn rows(&self) -> &[u32] {
        &self.rows[..self.grid()]
    }

    /// Iterate over the rows from top to bottom and cells from left to right.
    #[must_use = "cell values are produced by iterating"]
    pub fn cells(&self) -> impl ExactSizeIterator<Item = bool> + '_ {
        Cells {
            rows: self.rows().iter(),
            width: self.grid(),
            bits: 0,
            columns_left: 0,
        }
    }

    /// Return whether a cell is filled. Out-of-range positions return false.
    #[must_use]
    pub fn is_filled(&self, row: usize, column: usize) -> bool {
        row < self.grid() && column < self.grid() && self.rows[row] & (1 << column) != 0
    }

    /// Write newline-terminated rows of '#' and '.' characters.
    ///
    /// # Errors
    ///
    /// Returns an error if the output writer rejects text.
    pub fn write_ascii(&self, output: &mut impl Write) -> fmt::Result {
        for &bits in self.rows() {
            for column in 0..self.grid() {
                output.write_char(if bits & (1 << column) == 0 { '.' } else { '#' })?;
            }
            output.write_char('\n')?;
        }
        Ok(())
    }
}

struct Cells<'a> {
    rows: core::slice::Iter<'a, u32>,
    width: usize,
    bits: u32,
    columns_left: usize,
}

impl Iterator for Cells<'_> {
    type Item = bool;

    fn next(&mut self) -> Option<bool> {
        if self.columns_left == 0 {
            self.bits = *self.rows.next()?;
            self.columns_left = self.width;
        }
        let filled = self.bits & 1 != 0;
        self.bits >>= 1;
        self.columns_left -= 1;
        Some(filled)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.rows.len() * self.width + self.columns_left;
        (len, Some(len))
    }
}

impl ExactSizeIterator for Cells<'_> {}

/// A full identity alongside a resolved visual representation.
///
/// Equality compares the full identity and resolved visual. Compare
/// [patterns](Self::pattern) to compare shapes, or compare
/// [identities](Self::identity) to ignore the display settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identicon {
    identity: IdentityDigest,
    pattern: Pattern,
    color: [u8; 3],
    background: [u8; 3],
}

impl Identicon {
    /// Derive a default avatar from the exact input bytes.
    #[must_use]
    pub fn from_seed(seed: &[u8]) -> Self {
        Self::from_identity(IdentityDigest::from_seed(seed))
    }

    /// Derive a default avatar from exact namespace and seed bytes.
    #[must_use]
    pub fn in_namespace(namespace: &[u8], seed: &[u8]) -> Self {
        Self::from_identity(IdentityDigest::in_namespace(namespace, seed))
    }

    /// Derive a default avatar from a decimal ID in the empty namespace.
    ///
    /// Equivalent to hashing its canonical decimal ASCII bytes with
    /// [`Self::from_seed`]. For namespaced IDs use [`IdentityDigest::from_user_id`].
    #[must_use]
    pub fn from_user_id(id: u64) -> Self {
        Self::from_identity(IdentityDigest::from_user_id(b"", id))
    }

    /// Render a precomputed complete identity in the default visual format.
    #[must_use]
    pub fn from_identity(identity: IdentityDigest) -> Self {
        Self::with_config(identity, VisualConfig::default())
    }

    /// Resolve a visual configuration for a complete identity.
    #[must_use]
    pub fn with_config(identity: IdentityDigest, config: VisualConfig<'_>) -> Self {
        let pattern = derive_pattern(identity, config);
        let colors = config.palette.colors;
        let color = if let [color] = colors {
            *color
        } else {
            let color_byte = visual_block(identity, config, 3, 0)[0];
            colors[usize::from(color_byte) & (colors.len() - 1)]
        };
        Self {
            identity,
            pattern,
            color,
            background: config.palette.background,
        }
    }

    /// Borrow the full cryptographic digest.
    #[must_use]
    pub const fn identity(&self) -> &IdentityDigest {
        &self.identity
    }

    /// Borrow the binary pattern.
    #[must_use]
    pub const fn pattern(&self) -> &Pattern {
        &self.pattern
    }

    /// Get the selected opaque foreground as RGB8.
    #[must_use]
    pub const fn color(&self) -> [u8; 3] {
        self.color
    }

    /// Get the opaque background as RGB8.
    #[must_use]
    pub const fn background(&self) -> [u8; 3] {
        self.background
    }

    /// Return the grid as newline-terminated ASCII rows.
    #[cfg(feature = "alloc")]
    #[must_use]
    pub fn grid_ascii(&self) -> alloc::string::String {
        let grid = self.pattern.grid();
        let mut output = alloc::string::String::with_capacity(grid * (grid + 1));
        let _ = self.pattern.write_ascii(&mut output);
        output
    }
}

// Allow an eight-byte unaligned window starting at the last encoded row.
// DenseV1 starts its last full row at bit 702 (byte 87), so 96 bytes suffice.
const PATTERN_BYTES: usize = (MAX_GRID * MAX_GRID).div_ceil(64) * 8;

fn derive_pattern(identity: IdentityDigest, config: VisualConfig<'_>) -> Pattern {
    let mut bytes = [0; PATTERN_BYTES];
    bytes[..64].copy_from_slice(&visual_block(identity, config, 2, 0));
    if config.capacity().pattern_bits > 512 {
        bytes[64..].copy_from_slice(&visual_block(identity, config, 2, 1)[..PATTERN_BYTES - 64]);
    }
    decode_pattern(&bytes, config)
}

fn decode_pattern(bytes: &[u8; PATTERN_BYTES], config: VisualConfig<'_>) -> Pattern {
    let grid = config.profile.grid();
    let (height, width) = config.encoded_dimensions();
    let mut rows = [0; MAX_GRID];
    let mask = (1_u32 << width) - 1;
    for row in 0..height {
        let start = row * width;
        let mut window = [0; 8];
        window.copy_from_slice(&bytes[start / 8..][..8]);
        // Each row occupies at most 27 bits after alignment.
        let [a, b, c, d, ..] = (u64::from_le_bytes(window) >> (start % 8)).to_le_bytes();
        let packed = u32::from_le_bytes([a, b, c, d]) & mask;
        rows[row] = match config.symmetry {
            Symmetry::Horizontal => packed | (packed.reverse_bits() >> (32 - grid)),
            Symmetry::Vertical => {
                rows[grid - 1 - row] = packed;
                packed
            }
            Symmetry::None => packed,
        };
    }
    if rows.iter().all(|&row| row == 0) {
        rows[grid / 2] = 1 << (grid / 2);
    }
    Pattern {
        profile: config.profile,
        rows,
    }
}

fn visual_block(
    identity: IdentityDigest,
    config: VisualConfig<'_>,
    domain: u8,
    block: u8,
) -> [u8; 64] {
    let mut hash = Sha3_512::new();
    hash.update(VISUAL_DOMAIN);
    hash.update([domain, config.profile as u8, config.symmetry as u8, block]);
    hash.update(identity.as_bytes());
    hash.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::{PATTERN_BYTES, Symmetry, VisualConfig, VisualProfile, decode_pattern};

    #[test]
    fn every_pattern_bit_maps_to_exactly_its_independent_cell_and_reflection() {
        for profile in [VisualProfile::AvatarV1, VisualProfile::DenseV1] {
            let n = profile.grid();
            for symmetry in [Symmetry::Horizontal, Symmetry::Vertical, Symmetry::None] {
                let config = VisualConfig {
                    profile,
                    symmetry,
                    ..VisualConfig::default()
                };
                let width = if symmetry == Symmetry::Horizontal {
                    n.div_ceil(2)
                } else {
                    n
                };
                let count = if symmetry == Symmetry::None {
                    n * n
                } else {
                    n * n.div_ceil(2)
                };
                assert_eq!(config.capacity().pattern_bits, count);
                // Unused bits must neither draw cells nor suppress blank remapping.
                for bit in 0..=PATTERN_BYTES * 8 {
                    let mut raw = [0; PATTERN_BYTES];
                    if bit < PATTERN_BYTES * 8 {
                        raw[bit / 8] = 1 << (bit % 8);
                    }
                    let actual = decode_pattern(&raw, config);
                    for (i, filled) in actual.cells().enumerate() {
                        let (x, y) = (i % n, i / n);
                        let expected = if bit >= count {
                            x == n / 2 && y == n / 2
                        } else {
                            let col = if symmetry == Symmetry::Horizontal {
                                x.min(n - 1 - x)
                            } else {
                                x
                            };
                            let row = if symmetry == Symmetry::Vertical {
                                y.min(n - 1 - y)
                            } else {
                                y
                            };
                            row * width + col == bit
                        };
                        assert_eq!(
                            filled, expected,
                            "{profile:?} {symmetry:?} bit {bit} cell {i}"
                        );
                    }
                }
            }
        }
    }
}
