use core::fmt;

use crate::{DEFAULT_EDGE, DEFAULT_MARGIN, IMAGE_SIZE, Identicon, MARGIN};

/// Requested square raster size and minimum margin, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    edge: u32,
    margin: u32,
}

impl Layout {
    /// Largest supported raster edge, in pixels.
    pub const MAX_EDGE: u32 = 8192;

    /// Define an image size and minimum margin.
    ///
    /// The visual profile must also fit the layout. Use
    /// [`Renderer::new`] to check that each cell can occupy at least one pixel.
    ///
    /// # Errors
    ///
    /// Returns an error if the edge is zero or exceeds [`Self::MAX_EDGE`],
    /// if margins leave no room for an image, or if the RGB buffer length
    /// cannot be represented on this platform.
    pub fn new(edge: u32, margin: u32) -> Result<Self, LayoutError> {
        if edge == 0 || edge > Self::MAX_EDGE || margin > (edge - 1) / 2 {
            return Err(LayoutError(()));
        }
        let edge_len = usize::try_from(edge).map_err(|_| LayoutError(()))?;
        edge_len
            .checked_mul(edge_len)
            .and_then(|pixels| pixels.checked_mul(3))
            .filter(|&bytes| isize::try_from(bytes).is_ok())
            .ok_or(LayoutError(()))?;
        Ok(Self { edge, margin })
    }

    /// The full image edge length in pixels.
    #[must_use]
    pub const fn edge(self) -> u32 {
        self.edge
    }

    /// The minimum margin on each side in pixels.
    #[must_use]
    pub const fn margin(self) -> u32 {
        self.margin
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            edge: DEFAULT_EDGE,
            margin: DEFAULT_MARGIN,
        }
    }
}

/// A raster size or margin cannot preserve the selected pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutError(());

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("image dimensions or margin cannot fit the requested image")
    }
}

impl core::error::Error for LayoutError {}

/// A row or buffer is outside the renderer's specified bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderError(());

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("row index or RGB buffer length does not match the layout")
    }
}

impl core::error::Error for RenderError {}

/// A resolved renderer borrowing one identicon.
#[derive(Clone, Copy, Debug)]
pub struct Renderer<'a> {
    icon: &'a Identicon,
    edge: u32,
    pitch: usize,
    origin: usize,
}

impl<'a> Renderer<'a> {
    /// Resolve a layout with uniform, square cells and no cropping.
    ///
    /// Left and top margins get the smaller half of an odd remainder.
    /// Right and bottom margins then have one extra pixel.
    ///
    /// # Errors
    ///
    /// Returns an error if a cell would occupy less than one pixel.
    pub fn new(icon: &'a Identicon, layout: Layout) -> Result<Self, LayoutError> {
        let grid = icon.pattern().grid();
        let available = (layout.edge - layout.margin * 2) as usize;
        if available < grid {
            return Err(LayoutError(()));
        }
        Ok(Self::resolve(icon, layout.edge, available))
    }

    /// Resolve the default size of 420 pixels with a minimum 30-pixel margin.
    #[must_use]
    pub fn with_default_layout(icon: &'a Identicon) -> Self {
        Self::resolve(icon, DEFAULT_EDGE, IMAGE_SIZE - MARGIN * 2)
    }

    fn resolve(icon: &'a Identicon, edge: u32, available: usize) -> Self {
        let grid = icon.pattern().grid();
        let pitch = available / grid;
        let origin = (edge as usize - pitch * grid) / 2;
        Self {
            icon,
            edge,
            pitch,
            origin,
        }
    }

    /// Full edge length in pixels.
    #[must_use]
    pub const fn edge(&self) -> u32 {
        self.edge
    }

    /// Exact number of bytes required for one tightly packed RGB8 row.
    #[must_use]
    pub const fn rgb_row_len(&self) -> usize {
        self.edge as usize * 3
    }

    /// Exact number of bytes required for a tightly packed RGB8 image.
    #[must_use]
    pub const fn rgb_len(&self) -> usize {
        self.rgb_row_len() * self.edge as usize
    }

    /// Render one row into an exactly sized RGB8 buffer.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the row or buffer length is invalid.
    pub fn render_rgb_row(&self, row: usize, output: &mut [u8]) -> Result<(), RenderError> {
        if row >= self.edge as usize || output.len() != self.rgb_row_len() {
            return Err(RenderError(()));
        }
        self.paint_row(row, output);
        Ok(())
    }

    /// Render an entire image into an exactly sized row-major RGB8 buffer.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the buffer length is incorrect.
    pub fn render_rgb_into(&self, output: &mut [u8]) -> Result<(), RenderError> {
        if output.len() != self.rgb_len() {
            return Err(RenderError(()));
        }

        self.paint_image(output);
        Ok(())
    }

    fn paint_image(&self, output: &mut [u8]) {
        let stride = self.rgb_row_len();
        let band_len = stride * self.pitch;
        let (top, output) = output.split_at_mut(stride * self.origin);
        let (image, bottom) = output.split_at_mut(band_len * self.icon.pattern().grid());
        self.paint_repeat(top, 0);
        for (band, &bits) in image
            .chunks_exact_mut(band_len)
            .zip(self.icon.pattern().rows())
        {
            self.paint_repeat(band, bits);
        }
        self.paint_repeat(bottom, 0);
    }

    /// Render an entire image into a newly allocated RGB8 buffer.
    ///
    /// # Errors
    ///
    /// Returns an error if the RGB8 buffer cannot be allocated.
    #[cfg(feature = "alloc")]
    pub fn render_rgb(&self) -> Result<alloc::vec::Vec<u8>, alloc::collections::TryReserveError> {
        let mut output = allocate(self.rgb_len())?;
        self.paint_image(&mut output);
        Ok(output)
    }

    fn paint_repeat(&self, band: &mut [u8], bits: u32) {
        let stride = self.rgb_row_len();
        let Some((first, rest)) = band.split_at_mut_checked(stride) else {
            return;
        };
        self.paint_bits(bits, first);
        for output in rest.chunks_exact_mut(stride) {
            output.copy_from_slice(first);
        }
    }

    fn paint_row(&self, row: usize, output: &mut [u8]) {
        let cells = self.icon.pattern().rows();
        let bits = row
            .checked_sub(self.origin)
            .and_then(|inner| cells.get(inner / self.pitch))
            .copied()
            .unwrap_or_default();
        self.paint_bits(bits, output);
    }

    fn paint_bits(&self, bits: u32, output: &mut [u8]) {
        let bg = self.icon.background();
        if bits == 0 {
            fill(output, bg);
            return;
        }
        let span = self.pitch * 3;
        let cells = self.icon.pattern().grid();
        let (left, output) = output.split_at_mut(self.origin * 3);
        let (image, right) = output.split_at_mut(cells * span);
        fill(left, bg);
        fill(right, bg);

        // A cell run can reuse the same paint colour across a contiguous span.
        let mut remaining = cells;
        let mut bits = bits;
        let mut image = image;
        while remaining != 0 {
            let foreground = bits & 1 != 0;
            let run = if foreground {
                bits.trailing_ones()
            } else {
                bits.trailing_zeros()
            };
            let run = (run as usize).min(remaining);
            let (pixels, rest) = image.split_at_mut(run * span);
            fill(pixels, if foreground { self.icon.color() } else { bg });
            bits >>= run;
            image = rest;
            remaining -= run;
        }
    }

    /// Write a standalone SVG with the same geometry and colours as the raster.
    ///
    /// # Errors
    ///
    /// Returns an error if the supplied writer rejects text.
    #[cfg(feature = "svg")]
    pub fn write_svg(&self, output: &mut impl fmt::Write) -> fmt::Result {
        let edge = self.edge;
        let [br, bg, bb] = self.icon.background();
        let [fr, fg, fb] = self.icon.color();
        write!(
            output,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{edge}\" height=\"{edge}\" \
             viewBox=\"0 0 {edge} {edge}\" shape-rendering=\"crispEdges\"><path fill=\"#{br:02x}{bg:02x}{bb:02x}\" \
             d=\"M0 0h{edge}v{edge}H0z\"/><path fill=\"#{fr:02x}{fg:02x}{fb:02x}\" d=\""
        )?;
        let pitch = self.pitch;
        for (row, &bits) in self.icon.pattern().rows().iter().enumerate() {
            let y = self.origin + row * pitch;
            let mut pending = bits;
            while pending != 0 {
                let col = pending.trailing_zeros();
                let run = (pending >> col).trailing_ones();
                let x = self.origin + col as usize * pitch;
                let width = run as usize * pitch;
                write!(output, "M{x} {y}h{width}v{pitch}H{x}z")?;
                pending &= !(((1 << run) - 1) << col);
            }
        }
        output.write_str("\"/></svg>")
    }

    /// Write a streaming RGB8 PNG without allocating a full raster.
    ///
    /// # Errors
    ///
    /// Returns an error on scanline allocation failure or if the encoder
    /// or output writer fails.
    #[cfg(feature = "png")]
    pub fn write_png(&self, output: impl std::io::Write) -> Result<(), PngError> {
        use std::io::Write;
        let mut encoder = png::Encoder::new(output, self.edge, self.edge);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        // A two-colour image has long runs and repeated rows.
        encoder.set_compression(png::Compression::Fast);
        encoder.set_filter(png::Filter::Up);
        let mut row =
            allocate(self.rgb_row_len()).map_err(|err| PngError(PngIssue::Scanline(err)))?;
        let mut writer = encoder.write_header().map_err(PngError::encode)?;
        let mut stream = writer.stream_writer().map_err(PngError::encode)?;
        let cells = self.icon.pattern().rows();
        let bottom = self.edge as usize - self.origin - cells.len() * self.pitch;
        let bands = core::iter::once((0, self.origin))
            .chain(cells.iter().map(|&bits| (bits, self.pitch)))
            .chain(core::iter::once((0, bottom)));
        for (bits, repeat) in bands.filter(|&(_, repeat)| repeat != 0) {
            self.paint_bits(bits, &mut row);
            for _ in 0..repeat {
                stream
                    .write_all(&row)
                    .map_err(|err| PngError(PngIssue::Io(err)))?;
            }
        }
        stream.finish().map_err(PngError::encode)?;
        writer.finish().map_err(PngError::encode)
    }
}

impl Identicon {
    /// Return a PNG using the default raster layout.
    ///
    /// # Errors
    ///
    /// Returns an error on scanline allocation failure or PNG encoding failure.
    #[cfg(feature = "png")]
    pub fn to_png(&self) -> Result<alloc::vec::Vec<u8>, PngError> {
        let mut output = alloc::vec::Vec::new();
        self.write_png(&mut output)?;
        Ok(output)
    }

    /// Write a PNG using the default raster layout.
    ///
    /// # Errors
    ///
    /// Returns an error on scanline allocation failure or if the encoder
    /// or output writer fails.
    #[cfg(feature = "png")]
    pub fn write_png(&self, output: impl std::io::Write) -> Result<(), PngError> {
        Renderer::with_default_layout(self).write_png(output)
    }
}

fn fill(output: &mut [u8], color: [u8; 3]) {
    let [red, green, blue] = color;
    if red == green && green == blue {
        output.fill(red);
        return;
    }
    for pixel in output.chunks_exact_mut(3) {
        pixel.copy_from_slice(&color);
    }
}

#[cfg(feature = "alloc")]
fn allocate(len: usize) -> Result<alloc::vec::Vec<u8>, alloc::collections::TryReserveError> {
    let mut output = alloc::vec::Vec::new();
    output.try_reserve_exact(len)?;
    output.resize(len, 0);
    Ok(output)
}

#[cfg(feature = "png")]
#[derive(Debug)]
enum PngIssue {
    Scanline(alloc::collections::TryReserveError),
    Encoding(png::EncodingError),
    Io(std::io::Error),
}

/// Failure to allocate a scanline, encode PNG data, or write it.
#[cfg(feature = "png")]
#[derive(Debug)]
pub struct PngError(PngIssue);

#[cfg(feature = "png")]
impl PngError {
    fn encode(err: png::EncodingError) -> Self {
        Self(PngIssue::Encoding(err))
    }
}

#[cfg(feature = "png")]
impl fmt::Display for PngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            PngIssue::Scanline(err) => write!(f, "PNG scanline allocation failed: {err}"),
            PngIssue::Encoding(err) => write!(f, "PNG encoding failed: {err}"),
            PngIssue::Io(err) => write!(f, "PNG write failed: {err}"),
        }
    }
}

#[cfg(feature = "png")]
impl core::error::Error for PngError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match &self.0 {
            PngIssue::Scanline(err) => Some(err),
            PngIssue::Encoding(err) => Some(err),
            PngIssue::Io(err) => Some(err),
        }
    }
}
