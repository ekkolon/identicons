//! Deterministic GitHub-inspired binary identicons.
//!
//! Derive a full [SHA3-512 identity](IdentityDigest) from exact input bytes.
//! Derive a visual profile from the identity for display. Identicons are
//! lossy visual hints and cannot authenticate a person, device or key.
//!
//! ```
//! use identicon::Identicon;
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

#[cfg(feature = "legacy-v1")]
pub mod legacy_v1;

#[doc(inline)]
pub use identity::{IdentityDigest, IdentityHasher, ParseIdentityError, SeedLengthError};
#[cfg(feature = "png")]
#[doc(inline)]
pub use render::PngError;
#[doc(inline)]
pub use render::{Layout, LayoutError, RenderError, Renderer};
#[doc(inline)]
pub use visual::{
    Identicon, Palette, PaletteError, Pattern, Symmetry, VisualCapacity, VisualConfig,
    VisualProfile,
};

/// Edge length of a default raster in pixels.
pub const IMAGE_SIZE: usize = 420;
/// Default raster margin in pixels.
pub const MARGIN: usize = 30;
