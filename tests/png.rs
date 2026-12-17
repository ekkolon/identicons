//! PNG encoding and writer behaviour.

#![cfg(feature = "png")]

use identicons::{IMAGE_SIZE, Identicon, Renderer};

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
    let err = Identicon::from_seed(b"example")
        .write_png(BrokenWriter)
        .unwrap_err();
    assert_eq!(
        err.kind(),
        identicons::PngErrorKind::Io(std::io::ErrorKind::Other)
    );
    assert!(std::error::Error::source(&err).is_some());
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
    let renderer = Renderer::new(&icon, identicons::Layout::new(73, 4).unwrap()).unwrap();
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

    let err = renderer.write_png(Limited(png.len() - 3)).unwrap_err();
    assert_eq!(
        err.kind(),
        identicons::PngErrorKind::Io(std::io::ErrorKind::Other)
    );
}

#[test]
fn png_bands_cover_images_without_a_top_margin() {
    let icon = Identicon::from_seed(b"no-top-margin");
    for edge in [15, 16] {
        let renderer = Renderer::new(&icon, identicons::Layout::new(edge, 0).unwrap()).unwrap();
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

#[test]
fn indexed_png_preserves_pixels_at_byte_and_cell_boundaries() {
    use identicons::{Layout, Palette, PngFormat, Symmetry, VisualConfig, VisualProfile};
    use png::{BitDepth, ColorType, Transformations};

    for (profile, edge) in [
        (VisualProfile::AvatarV1, 15),
        (VisualProfile::AvatarV1, 16),
        (VisualProfile::AvatarV1, 17),
        (VisualProfile::DenseV1, 27),
        (VisualProfile::DenseV1, 63),
        (VisualProfile::DenseV1, 420),
    ] {
        let icon = VisualConfig::new(profile, Symmetry::None, Palette::DARK)
            .derive(b"example.test", b"packed pixels");
        let renderer = Renderer::new(&icon, Layout::for_profile(edge, profile).unwrap()).unwrap();
        let indexed = renderer.to_png(PngFormat::Indexed1).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(indexed));
        decoder.set_transformations(Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().color_type, ColorType::Indexed);
        assert_eq!(reader.info().bit_depth, BitDepth::One);

        let mut pixels = vec![0; renderer.rgb_len()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((frame.width, frame.height), (edge, edge));
        assert_eq!(frame.color_type, ColorType::Rgb);
        let mut expected = vec![0; renderer.rgb_len()];
        renderer.render_rgb_into(&mut expected).unwrap();
        assert_eq!(pixels, expected);
        assert_eq!(renderer.render_rgb().unwrap(), expected);
    }
}

#[test]
fn thumbnail_png_encodings_match_the_same_raster() {
    use identicons::{Layout, PngFormat, VisualConfig, VisualProfile};

    for profile in [
        VisualProfile::AvatarV1,
        VisualProfile::DenseV1,
        VisualProfile::BlocksV1,
        VisualProfile::ClassicV1,
    ] {
        let config = VisualConfig::default().with_profile(profile);
        let icon = config.derive(b"test", b"nonuniform");
        for edge in [27, 31, 32, 47, 64, 127] {
            let layout = Layout::for_thumbnail(edge, profile).unwrap();
            let renderer = Renderer::new(&icon, layout).unwrap();
            for format in [PngFormat::Rgb8, PngFormat::Indexed1] {
                let bytes = renderer.to_png(format).unwrap();
                assert_png_pixels(&bytes, &renderer);
            }
        }
    }
}

#[test]
fn compression_policy_preserves_decoded_pixels() {
    use identicons::{PngCompression, PngFormat, PngOptions};

    let icon = Identicon::from_seed(b"compression");
    let renderer = Renderer::with_default_layout(&icon);
    let expected = renderer.render_rgb().unwrap();
    for format in [PngFormat::Rgb8, PngFormat::Indexed1] {
        let options = PngOptions::new(format, PngCompression::Compact);
        let mut bytes = Vec::new();
        renderer
            .write_png_with_options(&mut bytes, options)
            .unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut rgb = vec![0; renderer.rgb_len()];
        let frame = reader.next_frame(&mut rgb).unwrap();
        assert_eq!(frame.buffer_size(), expected.len());
        assert_eq!(rgb, expected);
    }
}

#[test]
fn readme_avatars_match_v1_default_pixels() {
    for (seed, bytes) in [
        (
            b"alice".as_slice(),
            include_bytes!("../docs/images/alice.png").as_slice(),
        ),
        (
            b"bob".as_slice(),
            include_bytes!("../docs/images/bob.png").as_slice(),
        ),
    ] {
        let icon = Identicon::from_seed(seed);
        assert_png_pixels(bytes, &Renderer::with_default_layout(&icon));
    }
}

#[test]
fn readme_thumbnails_match_both_seeds_at_native_sizes() {
    use identicons::{Layout, VisualProfile};

    let alice: [&[u8]; 4] = [
        include_bytes!("../docs/images/alice-32.png"),
        include_bytes!("../docs/images/alice-64.png"),
        include_bytes!("../docs/images/alice-128.png"),
        include_bytes!("../docs/images/alice-256.png"),
    ];
    let bob: [&[u8]; 4] = [
        include_bytes!("../docs/images/bob-32.png"),
        include_bytes!("../docs/images/bob-64.png"),
        include_bytes!("../docs/images/bob-128.png"),
        include_bytes!("../docs/images/bob-256.png"),
    ];
    for (seed, images) in [("alice", alice), ("bob", bob)] {
        let icon = Identicon::from_seed(seed.as_bytes());
        for (edge, bytes) in [32, 64, 128, 256].into_iter().zip(images) {
            let layout = Layout::for_thumbnail(edge, VisualProfile::AvatarV1).unwrap();
            assert_png_pixels(bytes, &Renderer::new(&icon, layout).unwrap());
        }
    }
}

#[test]
fn readme_profile_examples_match_native_pixels() {
    use identicons::{Layout, VisualConfig, VisualProfile};

    let examples: [(VisualProfile, &[u8], &[u8]); 2] = [
        (
            VisualProfile::BlocksV1,
            include_bytes!("../docs/images/alice-blocks.png"),
            include_bytes!("../docs/images/bob-blocks.png"),
        ),
        (
            VisualProfile::ClassicV1,
            include_bytes!("../docs/images/alice-classic.png"),
            include_bytes!("../docs/images/bob-classic.png"),
        ),
    ];
    for (profile, alice, bob) in examples {
        let config = VisualConfig::default().with_profile(profile);
        let layout = Layout::for_thumbnail(160, profile).unwrap();
        for (seed, bytes) in [("alice", alice), ("bob", bob)] {
            let icon = config.derive(b"", seed.as_bytes());
            assert_png_pixels(bytes, &Renderer::new(&icon, layout).unwrap());
        }
    }
}

fn assert_png_pixels(bytes: &[u8], renderer: &Renderer<'_>) {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(frame.width, renderer.edge());
    assert_eq!(frame.height, renderer.edge());
    assert_eq!(frame.color_type, png::ColorType::Rgb);
    assert_eq!(
        &pixels[..frame.buffer_size()],
        renderer.render_rgb().unwrap()
    );
}

#[test]
fn explicit_default_layout_options_and_srgb_metadata() {
    use identicons::{PngCompression, PngFormat, PngOptions};

    let icon = Identicon::from_seed(b"alice");
    for format in [PngFormat::Rgb8, PngFormat::Indexed1] {
        let options = PngOptions::new(format, PngCompression::Compact);
        let collected = icon.to_png_with_options(options).unwrap();
        let mut streamed = Vec::new();
        icon.write_png_with_options(&mut streamed, options).unwrap();
        assert_eq!(collected, streamed);
        let mut decoder = png::Decoder::new(std::io::Cursor::new(collected));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        assert!(reader.info().srgb.is_some());
        let renderer = Renderer::with_default_layout(&icon);
        let mut pixels = vec![0; renderer.rgb_len()];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(pixels, renderer.render_rgb().unwrap());
    }
}
