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
