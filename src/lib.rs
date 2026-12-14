//! Deterministic GitHub-inspired binary identicons.
//!
//! Derive a full [SHA3-512 identity](IdentityDigest) from exact input bytes.
//! Derive a visual profile from the identity for display. Identicons are
//! lossy visual hints and cannot authenticate a person, device or key.
//!
//! ```
//! use identicons::Identicon;
//!
//! let icon = Identicon::from_seed(b"alice");
//! assert_eq!(icon.pattern().grid(), 15);
//! ```

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(any(test, feature = "std"))]
extern crate std;

mod identity;
mod palette;
mod render;
mod visual;

#[doc(inline)]
pub use identity::{
    IdentityDigest, IdentityHasher, ParseIdentityError, SeedLengthError, SeedLengthErrorKind,
};
#[doc(inline)]
pub use render::{Layout, LayoutError, LayoutErrorKind, RenderError, RenderErrorKind, Renderer};
#[cfg(feature = "png")]
#[doc(inline)]
pub use render::{PngCompression, PngError, PngErrorKind, PngFormat, PngOptions};
#[doc(inline)]
pub use visual::{
    Identicon, Palette, PaletteError, PaletteErrorKind, Pattern, Symmetry, VisualCapacity,
    VisualConfig, VisualProfile,
};

const DEFAULT_EDGE: u32 = 420;
const DEFAULT_MARGIN: u32 = 30;

/// Edge length of a default raster in pixels.
pub const IMAGE_SIZE: usize = DEFAULT_EDGE as usize;
/// Default raster margin in pixels.
pub const MARGIN: usize = DEFAULT_MARGIN as usize;
