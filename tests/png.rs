//! PNG encoding and writer behaviour.

#![cfg(feature = "png")]

use identicon::{IMAGE_SIZE, Identicon, Renderer};

#[test]
fn png_decodes_to_the_rendered_pixels() {
    for id in [0, 1, 2, 583_231, u64::from(u32::MAX), u64::MAX] {
        let icon = Identicon::from_user_id(id);
        let bytes = icon.to_png().unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes.as_slice()))
            .read_info()
            .unwrap();
        let mut buf = vec![0; reader.output_buffer_size().expect("output buffer size")];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(
            (info.width as usize, info.height as usize),
            (IMAGE_SIZE, IMAGE_SIZE)
        );
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        assert_eq!(
            &buf[..info.buffer_size()],
            Renderer::with_default_layout(&icon)
                .render_rgb()
                .unwrap()
                .as_slice()
        );
    }
}

#[test]
fn encoding_is_deterministic_with_the_same_encoder() {
    let a = Identicon::from_seed(b"example");
    let bytes = a.to_png().unwrap();
    assert_eq!(bytes, Identicon::from_seed(b"example").to_png().unwrap());
    let mut streamed = Vec::new();
    a.write_png(&mut streamed).unwrap();
    assert_eq!(bytes, streamed);
}

#[test]
fn writer_failure_is_propagated() {
    struct BrokenWriter;
    impl std::io::Write for BrokenWriter {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("injected writer failure"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    assert!(
        Identicon::from_seed(b"example")
            .write_png(BrokenWriter)
            .is_err()
    );
}

#[test]
fn odd_layout_and_late_io_failure() {
    struct Limited(usize);
    impl std::io::Write for Limited {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.0 == 0 {
                return Err(std::io::Error::other("injected late PNG write failure"));
            }
            let written = bytes.len().min(self.0);
            self.0 -= written;
            Ok(written)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let icon = Identicon::from_seed(b"odd-layout");
    let renderer = Renderer::new(&icon, identicon::Layout::new(73, 4).unwrap()).unwrap();
    let mut png = Vec::new();
    renderer.write_png(&mut png).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&png))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; renderer.rgb_len()];
    let info = reader.next_frame(&mut rgb).unwrap();
    assert_eq!((info.width, info.height), (73, 73));
    assert_eq!(rgb, renderer.render_rgb().unwrap());
    assert!(png.windows(4).any(|chunk| chunk == b"IEND"));

    assert!(renderer.write_png(Limited(png.len() - 3)).is_err());
}

#[test]
fn png_bands_cover_images_without_a_top_margin() {
    let icon = Identicon::from_seed(b"no-top-margin");
    for edge in [15, 16] {
        let renderer = Renderer::new(&icon, identicon::Layout::new(edge, 0).unwrap()).unwrap();
        let mut png = Vec::new();
        renderer.write_png(&mut png).unwrap();

        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut rgb = vec![0; renderer.rgb_len()];
        let info = reader.next_frame(&mut rgb).unwrap();
        assert_eq!((info.width, info.height), (edge, edge));
        assert_eq!(rgb, renderer.render_rgb().unwrap());
    }
}
