use core::fmt;

use crate::{DEFAULT_EDGE, DEFAULT_MARGIN, IMAGE_SIZE, Identicon, MARGIN, VisualProfile};

/// Requested square raster size and minimum margin, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    edge: u32,
    margin: u32,
    distribute: bool,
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
        if edge == 0 || edge > Self::MAX_EDGE {
            return Err(LayoutError(LayoutErrorKind::Edge(edge)));
        }
        if margin > (edge - 1) / 2 {
            return Err(LayoutError(LayoutErrorKind::Margin { edge, margin }));
        }
        let edge_len =
            usize::try_from(edge).map_err(|_| LayoutError(LayoutErrorKind::BufferSize))?;
        edge_len
            .checked_mul(edge_len)
            .and_then(|pixels| pixels.checked_mul(3))
            .filter(|&bytes| isize::try_from(bytes).is_ok())
            .ok_or(LayoutError(LayoutErrorKind::BufferSize))?;
        Ok(Self {
            edge,
            margin,
            distribute: false,
        })
    }

    /// Fit a V1 profile at the requested edge with proportional margins.
    ///
    /// The minimum margin scales from the default 30 pixels at 420 pixels.
    /// Small sizes reduce this margin as needed to keep every cell visible.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested edge is outside the supported
    /// range or smaller than the selected grid.
    pub fn for_profile(edge: u32, profile: VisualProfile) -> Result<Self, LayoutError> {
        let grid =
            u32::try_from(profile.grid()).map_err(|_| LayoutError(LayoutErrorKind::BufferSize))?;
        let available = edge
            .checked_sub(grid)
            .ok_or(LayoutError(LayoutErrorKind::Grid {
                available: edge,
                required: profile.grid(),
            }))?;
        Self::new(
            edge,
            (edge / (DEFAULT_EDGE / DEFAULT_MARGIN)).min(available / 2),
        )
    }

    /// Fit a centered thumbnail with a border of roughly one pixel per 32.
    ///
    /// Rounds grid boundaries to the nearest pixel. Cell widths and heights
    /// can differ by one pixel when the grid does not divide the inner edge.
    /// Both axes use the same boundaries, preserving reflection symmetry.
    /// Use [`Self::for_profile`] for uniform square cells.
    ///
    /// # Errors
    ///
    /// Returns an error if the edge is unsupported or the grid cannot fit.
    pub fn for_thumbnail(edge: u32, profile: VisualProfile) -> Result<Self, LayoutError> {
        let mut layout = Self::new(edge, 0)?;
        layout.validate_for(profile)?;
        let grid =
            u32::try_from(profile.grid()).map_err(|_| LayoutError(LayoutErrorKind::BufferSize))?;
        layout.margin = ((edge + 16) / 32).min((edge - grid) / 2);
        layout.distribute = true;
        Ok(layout)
    }

    /// Check that the selected profile fits before deriving an identity.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutErrorKind::Grid`] if a cell would occupy less than one pixel.
    pub fn validate_for(self, profile: VisualProfile) -> Result<(), LayoutError> {
        self.drawing_width(profile.grid()).map(|_| ())
    }

    fn drawing_width(self, required: usize) -> Result<usize, LayoutError> {
        let available = self.edge - self.margin * 2;
        if (available as usize) < required {
            return Err(LayoutError(LayoutErrorKind::Grid {
                available,
                required,
            }));
        }
        Ok(available as usize)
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
            distribute: false,
        }
    }
}

/// A raster size or margin cannot preserve the selected pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutError(LayoutErrorKind);

/// The reason for a [`LayoutError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LayoutErrorKind {
    /// The requested edge is outside the supported range.
    Edge(u32),
    /// The minimum margin consumes the drawing area.
    Margin {
        /// Requested edge in pixels.
        edge: u32,
        /// Requested margin in pixels.
        margin: u32,
    },
    /// The platform cannot represent a buffer of this size.
    BufferSize,
    /// The drawing area cannot fit one pixel per cell.
    Grid {
        /// Drawing width in pixels.
        available: u32,
        /// Minimum width in pixels.
        required: usize,
    },
}

impl LayoutError {
    /// Inspect the failure without parsing its display text.
    #[must_use]
    pub const fn kind(&self) -> LayoutErrorKind {
        self.0
    }
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            LayoutErrorKind::Edge(edge) => {
                write!(f, "edge {edge} px must be in 1..={}", Layout::MAX_EDGE)
            }
            LayoutErrorKind::Margin { edge, margin } => {
                write!(f, "margin {margin} px leaves no drawing area at {edge} px")
            }
            LayoutErrorKind::BufferSize => {
                f.write_str("RGB buffer size exceeds this platform's limit")
            }
            LayoutErrorKind::Grid {
                available,
                required,
            } => {
                write!(
                    f,
                    "the grid needs at least {required} px inside the margins, but only {available} px are available"
                )
            }
        }
    }
}

impl core::error::Error for LayoutError {}

/// A row or buffer is outside the renderer's specified bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderError(RenderErrorKind);

/// The reason for a [`RenderError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RenderErrorKind {
    /// The requested row is outside the image.
    Row {
        /// Zero-based row requested.
        row: usize,
        /// Image height in pixels.
        edge: u32,
    },
    /// The output slice must have the exact required size.
    Buffer {
        /// Supplied length in bytes.
        actual: usize,
        /// Required length in bytes.
        expected: usize,
    },
    /// A strided image cannot fit one complete row in its stride.
    Stride {
        /// Supplied stride in bytes.
        actual: usize,
        /// Minimum stride in bytes.
        minimum: usize,
    },
    /// The strided buffer is shorter than its last active pixel.
    BufferTooSmall {
        /// Supplied length in bytes.
        actual: usize,
        /// Minimum length in bytes.
        minimum: usize,
    },
    /// The strided buffer length cannot be represented on this platform.
    BufferSize,
}

impl RenderError {
    /// Inspect the failure without parsing its display text.
    #[must_use]
    pub const fn kind(&self) -> RenderErrorKind {
        self.0
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            RenderErrorKind::Row { row, edge } => write!(f, "row {row} is outside 0..{edge}"),
            RenderErrorKind::Buffer { actual, expected } => {
                write!(f, "pixel buffer has {actual} bytes, expected {expected}")
            }
            RenderErrorKind::Stride { actual, minimum } => {
                write!(f, "stride has {actual} bytes, requires at least {minimum}")
            }
            RenderErrorKind::BufferTooSmall { actual, minimum } => {
                write!(
                    f,
                    "pixel buffer has {actual} bytes, requires at least {minimum}"
                )
            }
            RenderErrorKind::BufferSize => {
                f.write_str("strided buffer size exceeds this platform's limit")
            }
        }
    }
}

impl core::error::Error for RenderError {}

/// A resolved renderer borrowing one identicon.
#[derive(Clone, Copy, Debug)]
pub struct Renderer<'a> {
    icon: &'a Identicon,
    edge: u32,
    // Bit i marks a cell one pixel wider and taller than the base pitch.
    wide: u32,
    pitch: usize,
    origin: usize,
}

impl<'a> Renderer<'a> {
    /// Resolve a layout without cropping any cells.
    ///
    /// Left and top margins get the smaller half of an odd remainder.
    /// Right and bottom margins then have one extra pixel.
    ///
    /// # Errors
    ///
    /// Returns an error if a cell would occupy less than one pixel.
    pub fn new(icon: &'a Identicon, layout: Layout) -> Result<Self, LayoutError> {
        let available = layout.drawing_width(icon.pattern().grid())?;
        Ok(Self::resolve(
            icon,
            layout.edge,
            available,
            layout.distribute,
        ))
    }

    /// Resolve the default size of 420 pixels with a minimum 30-pixel margin.
    #[must_use]
    pub fn with_default_layout(icon: &'a Identicon) -> Self {
        Self::resolve(icon, DEFAULT_EDGE, IMAGE_SIZE - MARGIN * 2, false)
    }

    fn resolve(icon: &'a Identicon, edge: u32, available: usize, distribute: bool) -> Self {
        let grid = icon.pattern().grid();
        let pitch = available / grid;
        let span = if distribute { available } else { pitch * grid };
        let origin = (edge as usize - span) / 2;
        let remainder = span - pitch * grid;
        let mut wide = 0;
        if remainder != 0 {
            // Incremental nearest-integer rounding. Both V1 grids are odd,
            // so no boundary can land on a half-pixel tie.
            let mut error = grid / 2;
            for cell in 0..grid {
                error += remainder;
                if error >= grid {
                    wide |= 1 << cell;
                    error -= grid;
                }
            }
        }
        Self {
            icon,
            edge,
            wide,
            pitch,
            origin,
        }
    }

    // Each preceding wide cell advances the boundary by one extra pixel.
    // The grid has at most 27 cells, so all shifts fit in u32.
    fn boundary(&self, index: usize) -> usize {
        self.origin + index * self.pitch + (self.wide & ((1 << index) - 1)).count_ones() as usize
    }

    fn cell_size(&self, index: usize) -> usize {
        self.pitch + ((self.wide >> index) & 1) as usize
    }

    fn spans(&self, bits: u32) -> impl Iterator<Item = (usize, usize)> + '_ {
        foreground_runs(bits).map(|(start, len)| (self.boundary(start), self.boundary(start + len)))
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
        if row >= self.edge as usize {
            return Err(RenderError(RenderErrorKind::Row {
                row,
                edge: self.edge,
            }));
        }
        check_buffer(output.len(), self.rgb_row_len())?;
        self.paint_row(row, output);
        Ok(())
    }

    /// Render an entire image into an exactly sized row-major RGB8 buffer.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the buffer length is incorrect.
    pub fn render_rgb_into(&self, output: &mut [u8]) -> Result<(), RenderError> {
        check_buffer(output.len(), self.rgb_len())?;

        self.paint_image(output);
        Ok(())
    }

    /// Exact number of bytes required for one tightly packed opaque RGBA8 row.
    #[must_use]
    pub const fn rgba_row_len(&self) -> usize {
        self.edge as usize * 4
    }

    /// Exact number of bytes required for a tightly packed opaque RGBA8 image.
    #[must_use]
    pub const fn rgba_len(&self) -> usize {
        self.rgba_row_len() * self.edge as usize
    }

    /// Render one opaque RGBA8 row into an exactly sized buffer.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the row or buffer length is invalid.
    pub fn render_rgba_row(&self, row: usize, output: &mut [u8]) -> Result<(), RenderError> {
        if row >= self.edge as usize {
            return Err(RenderError(RenderErrorKind::Row {
                row,
                edge: self.edge,
            }));
        }
        check_buffer(output.len(), self.rgba_row_len())?;
        self.paint_rgba_bits(self.row_bits(row), output);
        Ok(())
    }

    /// Render a tightly packed row-major RGBA8 image with alpha set to 255.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the buffer length is incorrect.
    pub fn render_rgba_into(&self, output: &mut [u8]) -> Result<(), RenderError> {
        check_buffer(output.len(), self.rgba_len())?;
        self.render_rgba_strided(self.rgba_row_len(), output)
    }

    /// Render RGB8 into a buffer whose rows start `stride` bytes apart.
    ///
    /// Padding between rows and bytes after the final row remain unchanged.
    /// The buffer must extend through the last active pixel; padding after
    /// the last row is optional.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the stride or buffer is invalid.
    pub fn render_rgb_strided(&self, stride: usize, output: &mut [u8]) -> Result<(), RenderError> {
        self.paint_strided(stride, self.rgb_row_len(), output, Self::paint_bits)
    }

    /// Render opaque RGBA8 into a buffer whose rows start `stride` bytes apart.
    ///
    /// All active pixels have alpha 255. Padding and trailing bytes remain
    /// unchanged, as with [`Self::render_rgb_strided`].
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the stride or buffer is invalid.
    pub fn render_rgba_strided(&self, stride: usize, output: &mut [u8]) -> Result<(), RenderError> {
        self.paint_strided(stride, self.rgba_row_len(), output, Self::paint_rgba_bits)
    }

    /// Bytes required for one packed one-bit indexed scanline.
    ///
    /// Index zero denotes the background and one denotes the foreground.
    /// The leftmost pixel occupies the most significant bit. Unused bits
    /// at the end of the row are zero.
    #[must_use]
    pub const fn indexed_row_len(&self) -> usize {
        (self.edge as usize).div_ceil(8)
    }

    /// Bytes required for a tightly packed one-bit indexed image.
    #[must_use]
    pub const fn indexed_len(&self) -> usize {
        self.indexed_row_len() * self.edge as usize
    }

    /// Render a packed one-bit indexed row.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the row or buffer length is invalid.
    pub fn render_indexed_row(&self, row: usize, output: &mut [u8]) -> Result<(), RenderError> {
        if row >= self.edge as usize {
            return Err(RenderError(RenderErrorKind::Row {
                row,
                edge: self.edge,
            }));
        }
        check_buffer(output.len(), self.indexed_row_len())?;
        self.paint_indices(self.row_bits(row), output);
        Ok(())
    }

    /// Render a tightly packed one-bit indexed image.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the buffer length is incorrect.
    pub fn render_indexed_into(&self, output: &mut [u8]) -> Result<(), RenderError> {
        check_buffer(output.len(), self.indexed_len())?;
        self.render_indexed_strided(self.indexed_row_len(), output)
    }

    /// Render a one-bit indexed image into a strided buffer.
    ///
    /// Padding between rows and trailing bytes remain unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error without writing if the stride or buffer is invalid.
    pub fn render_indexed_strided(
        &self,
        stride: usize,
        output: &mut [u8],
    ) -> Result<(), RenderError> {
        self.paint_strided(stride, self.indexed_row_len(), output, Self::paint_indices)
    }

    fn paint_strided(
        &self,
        stride: usize,
        row_len: usize,
        output: &mut [u8],
        mut paint: impl FnMut(&Self, u32, &mut [u8]),
    ) -> Result<(), RenderError> {
        if stride < row_len {
            return Err(RenderError(RenderErrorKind::Stride {
                actual: stride,
                minimum: row_len,
            }));
        }
        let edge = self.edge as usize;
        let minimum = stride
            .checked_mul(edge - 1)
            .and_then(|offset| offset.checked_add(row_len))
            .filter(|&bytes| isize::try_from(bytes).is_ok())
            .ok_or(RenderError(RenderErrorKind::BufferSize))?;
        if output.len() < minimum {
            return Err(RenderError(RenderErrorKind::BufferTooSmall {
                actual: output.len(),
                minimum,
            }));
        }

        let mut row = 0;
        for (bits, repeat) in self.bands() {
            let start = row * stride;
            let (prefix, rest) = output[start..minimum].split_at_mut(row_len);
            paint(self, bits, prefix);
            // Copy only active pixels. Never overwrite inter-row padding.
            for next in 1..repeat {
                let offset = next * stride - row_len;
                rest[offset..offset + row_len].copy_from_slice(prefix);
            }
            row += repeat;
        }
        Ok(())
    }

    fn paint_rgba_bits(&self, bits: u32, output: &mut [u8]) {
        let [r, g, b] = self.icon.background();
        let background = [r, g, b, 255];
        for pixel in output.chunks_exact_mut(4) {
            pixel.copy_from_slice(&background);
        }
        let [r, g, b] = self.icon.color();
        let foreground = [r, g, b, 255];
        for (start, end) in self.spans(bits) {
            for pixel in output[start * 4..end * 4].chunks_exact_mut(4) {
                pixel.copy_from_slice(&foreground);
            }
        }
    }

    fn paint_image(&self, output: &mut [u8]) {
        let stride = self.rgb_row_len();
        let mut start = 0;
        for (bits, repeat) in self.bands() {
            let end = start + repeat * stride;
            self.paint_repeat(&mut output[start..end], bits);
            start = end;
        }
    }

    /// Render an entire image into a newly allocated RGB8 buffer.
    ///
    /// # Errors
    ///
    /// Returns an error if the RGB8 buffer cannot be allocated.
    #[cfg(feature = "alloc")]
    pub fn render_rgb(&self) -> Result<alloc::vec::Vec<u8>, alloc::collections::TryReserveError> {
        let mut output = alloc::vec::Vec::new();
        let length = self.rgb_len();
        output.try_reserve_exact(length)?;
        // One- and two-scanline bands offer little reuse. A single
        // zero-fill keeps the short-row path cheaper.
        if self.pitch <= 2 {
            output.resize(length, 0);
            self.paint_image(&mut output);
            return Ok(output);
        }

        let stride = self.rgb_row_len();
        for (bits, repeat) in self.bands() {
            let start = output.len();
            output.resize(start + stride, 0);
            self.paint_bits(bits, &mut output[start..]);
            // Reuse already painted rows. Each copy doubles the available band,
            // up to the number of rows requested by the layout.
            let mut rows = 1;
            while rows < repeat {
                let copies = rows.min(repeat - rows);
                output.extend_from_within(start..start + copies * stride);
                rows += copies;
            }
        }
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
        self.paint_bits(self.row_bits(row), output);
    }

    fn row_bits(&self, row: usize) -> u32 {
        let cells = self.icon.pattern().rows();
        let Some(inner) = row.checked_sub(self.origin) else {
            return 0;
        };
        let index = if self.wide == 0 {
            inner / self.pitch
        } else {
            // Invert rounded boundaries by sampling the pixel center.
            let span = self.edge as usize - 2 * self.origin;
            (inner * cells.len() + cells.len() / 2) / span
        };
        cells.get(index).copied().unwrap_or_default()
    }

    fn paint_bits(&self, bits: u32, output: &mut [u8]) {
        let bg = self.icon.background();
        if bits == 0 {
            fill(output, bg);
            return;
        }
        let mut cursor = 0;
        for (start, end) in self.spans(bits) {
            fill(&mut output[cursor..start * 3], bg);
            fill(&mut output[start * 3..end * 3], self.icon.color());
            cursor = end * 3;
        }
        fill(&mut output[cursor..], bg);
    }

    /// Return a display value that formats the SVG directly into its writer.
    ///
    /// This is useful with `write!` on an I/O writer or a string.
    #[cfg(feature = "svg")]
    #[must_use]
    pub fn svg(&self) -> impl fmt::Display + '_ {
        Svg(self)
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
        for (row, &bits) in self.icon.pattern().rows().iter().enumerate() {
            let y = self.boundary(row);
            let height = self.cell_size(row);
            for (x, end) in self.spans(bits) {
                write_svg_run(output, [x, y, end - x, height, x])?;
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
        self.write_png_with_format(output, PngFormat::Rgb8)
    }

    /// Return a PNG using this layout and pixel encoding.
    ///
    /// # Errors
    ///
    /// Returns an error if scanline or output-buffer allocation fails, or if
    /// encoding fails. Internal encoder allocations may still abort on OOM.
    #[cfg(feature = "png")]
    pub fn to_png(&self, format: PngFormat) -> Result<alloc::vec::Vec<u8>, PngError> {
        self.to_png_with_options(PngOptions::new(format, PngCompression::default()))
    }

    /// Return a PNG with an explicit pixel encoding and compression strategy.
    ///
    /// # Errors
    ///
    /// Returns an error on scanline or collected-buffer allocation failure,
    /// or encoding failure. Internal encoder allocations may still abort on OOM.
    #[cfg(feature = "png")]
    pub fn to_png_with_options(
        &self,
        options: PngOptions,
    ) -> Result<alloc::vec::Vec<u8>, PngError> {
        let mut output = PngBuffer::default();
        self.write_png_with_options(&mut output, options)?;
        Ok(output.0)
    }

    /// Write a streaming PNG with an explicit pixel encoding.
    ///
    /// Both encodings preserve the same RGB colours and raster geometry.
    /// Indexed output packs the two palette entries into one bit per pixel.
    ///
    /// # Errors
    ///
    /// Returns an error if scanline allocation, encoding, or writing fails.
    #[cfg(feature = "png")]
    pub fn write_png_with_format(
        &self,
        output: impl std::io::Write,
        format: PngFormat,
    ) -> Result<(), PngError> {
        self.write_png_with_options(
            output,
            PngOptions {
                format,
                ..PngOptions::default()
            },
        )
    }

    /// Write a streaming PNG with explicit pixel encoding and compression.
    ///
    /// # Errors
    ///
    /// Returns an error if scanline allocation, encoding, or writing fails.
    #[cfg(feature = "png")]
    pub fn write_png_with_options(
        &self,
        output: impl std::io::Write,
        options: PngOptions,
    ) -> Result<(), PngError> {
        use std::io::Write;

        let mut encoder = png::Encoder::new(output, self.edge, self.edge);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let [br, bg, bb] = self.icon.background();
        let [fr, fg, fb] = self.icon.color();
        let palette = [br, bg, bb, fr, fg, fb];
        let stride = match options.format {
            PngFormat::Rgb8 => {
                encoder.set_color(png::ColorType::Rgb);
                encoder.set_depth(png::BitDepth::Eight);
                self.rgb_row_len()
            }
            PngFormat::Indexed1 => {
                encoder.set_color(png::ColorType::Indexed);
                encoder.set_depth(png::BitDepth::One);
                encoder.set_palette(palette.as_slice());
                self.indexed_row_len()
            }
        };
        // A two-colour image has long runs and repeated rows.
        encoder.set_compression(match options.compression {
            PngCompression::Fast => png::Compression::Fast,
            PngCompression::Compact => png::Compression::Balanced,
        });
        encoder.set_filter(png::Filter::Up);
        let mut row = allocate_scanline(stride)?;
        let mut writer = encoder.write_header().map_err(PngError::encode)?;
        let mut stream = writer.stream_writer().map_err(PngError::encode)?;
        for (bits, repeat) in self.bands() {
            match options.format {
                PngFormat::Rgb8 => self.paint_bits(bits, &mut row),
                PngFormat::Indexed1 => self.paint_indices(bits, &mut row),
            }
            for _ in 0..repeat {
                stream
                    .write_all(&row)
                    .map_err(|err| PngError(PngIssue::Io(err)))?;
            }
        }
        stream.finish().map_err(PngError::encode)?;
        writer.finish().map_err(PngError::encode)
    }

    fn bands(&self) -> impl Iterator<Item = (u32, usize)> + '_ {
        let cells = self.icon.pattern().rows();
        let bottom = self.edge as usize - self.boundary(cells.len());
        core::iter::once((0, self.origin))
            .chain(
                cells
                    .iter()
                    .enumerate()
                    .map(|(row, &bits)| (bits, self.cell_size(row))),
            )
            .chain(core::iter::once((0, bottom)))
            .filter(|&(_, repeat)| repeat != 0)
    }

    fn paint_indices(&self, bits: u32, output: &mut [u8]) {
        output.fill(0);
        for (start, limit) in self.spans(bits) {
            let end = limit - 1;
            let first_byte = start / 8;
            let last_byte = end / 8;
            // PNG stores the leftmost pixel in the most significant bit.
            let first_mask = u8::MAX >> (start % 8);
            let last_mask = u8::MAX << (7 - end % 8);
            if first_byte == last_byte {
                output[first_byte] |= first_mask & last_mask;
            } else {
                output[first_byte] |= first_mask;
                output[first_byte + 1..last_byte].fill(u8::MAX);
                output[last_byte] |= last_mask;
            }
        }
    }
}

impl Identicon {
    /// Return a PNG using the default raster layout.
    ///
    /// # Errors
    ///
    /// Returns an error on scanline or output-buffer allocation failure, or
    /// PNG encoding failure. Internal encoder allocations may still abort on OOM.
    #[cfg(feature = "png")]
    pub fn to_png(&self) -> Result<alloc::vec::Vec<u8>, PngError> {
        Renderer::with_default_layout(self).to_png(PngFormat::default())
    }

    /// Return a PNG with explicit encoding options using the default layout.
    ///
    /// # Errors
    ///
    /// Returns an error on scanline or collected-buffer allocation failure,
    /// or encoding failure. Internal encoder allocations may still abort on OOM.
    #[cfg(feature = "png")]
    pub fn to_png_with_options(
        &self,
        options: PngOptions,
    ) -> Result<alloc::vec::Vec<u8>, PngError> {
        Renderer::with_default_layout(self).to_png_with_options(options)
    }

    /// Write a PNG with explicit encoding options using the default layout.
    ///
    /// # Errors
    ///
    /// Returns an error if scanline allocation, encoding or writing fails.
    #[cfg(feature = "png")]
    pub fn write_png_with_options(
        &self,
        output: impl std::io::Write,
        options: PngOptions,
    ) -> Result<(), PngError> {
        Renderer::with_default_layout(self).write_png_with_options(output, options)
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

#[cfg(feature = "svg")]
struct Svg<'renderer, 'icon>(&'renderer Renderer<'icon>);

#[cfg(feature = "svg")]
impl fmt::Display for Svg<'_, '_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write_svg(output)
    }
}

#[cfg(feature = "svg")]
fn write_svg_run(output: &mut impl fmt::Write, coordinates: [usize; 5]) -> fmt::Result {
    // One command byte and up to MAX_EDGE's decimal digits per coordinate.
    const DIGITS: usize = Layout::MAX_EDGE.ilog10() as usize + 1;
    let mut command = [0; 5 * (1 + DIGITS) + 1];
    let mut end = 0;
    for (marker, mut value) in b"M hvH".iter().copied().zip(coordinates) {
        command[end] = marker;
        end += 1;
        let start = end;
        loop {
            command[end] = b"0123456789"[value % 10];
            end += 1;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        command[start..end].reverse();
    }
    command[end] = b'z';
    output.write_str(core::str::from_utf8(&command[..=end]).map_err(|_| fmt::Error)?)
}

fn foreground_runs(mut bits: u32) -> impl Iterator<Item = (usize, usize)> {
    core::iter::from_fn(move || {
        if bits == 0 {
            return None;
        }
        let column = bits.trailing_zeros();
        let run = (bits >> column).trailing_ones();
        bits &= !(((1 << run) - 1) << column);
        Some((column as usize, run as usize))
    })
}

fn check_buffer(actual: usize, expected: usize) -> Result<(), RenderError> {
    if actual == expected {
        Ok(())
    } else {
        Err(RenderError(RenderErrorKind::Buffer { actual, expected }))
    }
}

/// Pixel encoding for an identicon PNG.
#[cfg(feature = "png")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum PngFormat {
    /// Three 8-bit RGB channels per pixel.
    #[default]
    Rgb8,
    /// Two-entry sRGB palette with one bit per pixel.
    Indexed1,
}

/// Options for streaming PNG encoding.
#[cfg(feature = "png")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PngOptions {
    /// Colour type and bit depth.
    pub format: PngFormat,
    /// CPU time and encoded-size tradeoff.
    pub compression: PngCompression,
}

#[cfg(feature = "png")]
impl PngOptions {
    /// Select the pixel format and compression strategy.
    #[must_use]
    pub const fn new(format: PngFormat, compression: PngCompression) -> Self {
        Self {
            format,
            compression,
        }
    }
}

/// Compression strategy for a lossless identicon PNG.
#[cfg(feature = "png")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum PngCompression {
    /// Fast encoding, suited to generating avatars on demand.
    #[default]
    Fast,
    /// Spend more CPU time on reducing encoded file size.
    Compact,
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

// The standard Vec writer grows infallibly. Reserve before every append so
// the collector can report allocation failures without allocating an error.
#[cfg(feature = "png")]
#[derive(Default)]
struct PngBuffer(alloc::vec::Vec<u8>);

#[cfg(feature = "png")]
impl std::io::Write for PngBuffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .try_reserve(bytes.len())
            .map_err(|_| std::io::ErrorKind::OutOfMemory)?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(feature = "png")]
fn allocate_scanline(len: usize) -> Result<alloc::vec::Vec<u8>, PngError> {
    let mut output = alloc::vec::Vec::new();
    output
        .try_reserve_exact(len)
        .map_err(|err| PngError(PngIssue::Scanline(err)))?;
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
/// The stage or I/O category of a [`PngError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PngErrorKind {
    /// Reserving the scanline failed.
    Allocation,
    /// The encoder returned a non-I/O error.
    Encoding,
    /// Writing the PNG failed, including errors reported through the encoder.
    /// A collected output buffer that cannot grow reports `OutOfMemory` here.
    Io(std::io::ErrorKind),
}

#[cfg(feature = "png")]
impl PngError {
    /// Classify the failure while keeping the original error in the source chain.
    #[must_use]
    pub fn kind(&self) -> PngErrorKind {
        match &self.0 {
            PngIssue::Scanline(_) => PngErrorKind::Allocation,
            PngIssue::Io(err) | PngIssue::Encoding(png::EncodingError::IoError(err)) => {
                PngErrorKind::Io(err.kind())
            }
            PngIssue::Encoding(_) => PngErrorKind::Encoding,
        }
    }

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

#[cfg(test)]
mod tests {
    use super::{Layout, Renderer};
    use crate::{VisualConfig, VisualProfile};

    #[test]
    fn rounded_boundaries_are_symmetric_and_cover_every_cell() {
        for profile in [VisualProfile::AvatarV1, VisualProfile::DenseV1] {
            let icon = VisualConfig::default()
                .with_profile(profile)
                .derive(b"", b"");
            let grid = profile.grid();
            for edge in u32::try_from(grid).unwrap()..=Layout::MAX_EDGE {
                let layout = Layout::for_thumbnail(edge, profile).unwrap();
                let renderer = Renderer::new(&icon, layout).unwrap();
                let margin = layout.margin() as usize;
                let span = edge as usize - 2 * margin;
                for i in 0..grid {
                    let start = renderer.boundary(i);
                    let end = renderer.boundary(i + 1);
                    assert_eq!(start, margin + (i * span + grid / 2) / grid);
                    assert_eq!(start + renderer.boundary(grid - i), edge as usize);
                    assert_eq!(end - start, renderer.cell_size(i));
                    assert!(start < end);
                }
            }
        }
    }
}
