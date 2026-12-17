//! Deterministic geometric avatars from arbitrary bytes.
//!
//! Identicons provide reproducible visual representations without storing
//! images or contacting a service. The core requires neither the standard
//! library nor a heap allocator.
//!
//! # Quick start
//!
//! Derive a default avatar from a stable, opaque identifier.
//!
//! ```
//! use identicons::Identicon;
//!
//! let icon = Identicon::from_seed(b"alice");
//! assert_eq!(icon.pattern().grid(), 15);
//! ```
//!
//! # Identity and namespaces
//!
//! An [`IdentityDigest`] is a complete, unkeyed SHA3-512 fingerprint of
//! exact namespace and seed bytes. Different applications or identifier
//! types should use distinct namespaces. A numeric ID and its canonical
//! decimal ASCII representation intentionally share the same identity.
//!
//! ```
//! use identicons::Identicon;
//!
//! let account = Identicon::in_namespace(b"app.accounts", b"42");
//! let username = Identicon::in_namespace(b"app.names", b"42");
//! assert_ne!(account.identity(), username.identity());
//! ```
//!
//! Use [`IdentityHasher`] for inputs of known length that cannot be held
//! in memory at once. Store [`IdentityDigest::FORMAT`] alongside persisted
//! digests if more than one identity format is in use.
//!
//! # Visual configuration and rendering
//!
//! [`VisualConfig`] selects the grid profile, symmetry and palette.
//! [`Layout`] determines the raster size and minimum margin.
//! [`Renderer`] resolves these settings without changing the identity.
//! Use [`Layout::for_thumbnail`] for a narrow, proportional border or
//! [`Layout::for_profile`] to keep every cell square.
//!
//! ```
//! use identicons::{Layout, Palette, Renderer, Symmetry, VisualConfig, VisualProfile};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let config = VisualConfig::default()
//!     .with_profile(VisualProfile::DenseV1)
//!     .with_symmetry(Symmetry::Vertical)
//!     .with_palette(Palette::DARK);
//! let icon = config.derive(b"app.accounts", b"alice");
//! let renderer = Renderer::new(&icon, Layout::for_profile(64, config.profile)?)?;
//! let mut pixels = [0; 64 * 64 * 4];
//! renderer.render_rgba_into(&mut pixels)?;
//! # Ok(())
//! # }
//! ```
//!
//! RGB8 and opaque RGBA8 output support tightly packed rows and caller-owned
//! strided buffers. One-bit indexed buffers store background as zero and
//! foreground as one, with the most significant bit first. Use
//! [`Pattern::rows`] or [`Pattern::cells`] to implement custom drawing.
//! A layout must preserve at least one pixel per cell.
//! For a 32-pixel `AvatarV1` image, [`Layout::new(32, 1)`](Layout::new) fits
//! two-pixel cells; the default proportional margin fits one-pixel cells.
//!
//! # Cargo features
//!
//! No features are enabled by default.
//!
//! - `alloc`: owned RGB buffers and ASCII strings.
//! - `std`: standard library support, including `alloc`.
//! - `png`: streaming RGB8 or one-bit indexed PNG, including `std`.
//! - `svg`: allocation-free SVG formatting.
//!
//! # Security and compatibility
//!
//! Identicons are lossy visual hints and cannot authenticate a person,
//! device or key. A digest does not conceal guessable input. Use opaque
//! identifiers, not credentials or sensitive personal data.
//!
//! Bound input lengths, image dimensions and concurrent work in services.
//! PNG output can allocate within the underlying encoder even when the
//! destination is streamed. V1 identity and decoded RGB pixels are stable
//! for fixed inputs and settings; encoded PNG bytes can vary by encoder
//! version and compression strategy.
//!
//! See the [V1 specification](https://github.com/ekkolon/identicons/blob/main/docs/formats.md)
//! and [security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md)
//! for the precise contract.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(target_pointer_width = "16")]
compile_error!("identicons requires a target with at least 32-bit pointers");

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
