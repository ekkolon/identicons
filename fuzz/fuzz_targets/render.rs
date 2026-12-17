#![no_main]

use identicons::{
    Identicon, IdentityDigest, Layout, Palette, PngFormat, Renderer, Symmetry, VisualConfig,
    VisualProfile,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Some((&[flags, size, margin, r, g, b, raw0, raw1, raw2, raw3], seed)) =
        bytes.split_first_chunk::<10>()
    else {
        return;
    };
    let palette_input: Vec<[u8; 3]> = seed
        .chunks_exact(3)
        .take(65)
        .map(|rgb| [rgb[0], rgb[1], rgb[2]])
        .collect();
    let palette = Palette::new(&palette_input, [r, g, b]).map_or(Palette::LIGHT, |palette| palette);
    let raw = u32::from_le_bytes([raw0, raw1, raw2, raw3]);
    let _ = Layout::new(raw, u32::from(margin));

    let config = VisualConfig::new(
        match flags & 0x41 {
            0 => VisualProfile::AvatarV1,
            1 => VisualProfile::DenseV1,
            64 => VisualProfile::BlocksV1,
            _ => VisualProfile::ClassicV1,
        },
        match (flags >> 1) & 3 {
            0 => Symmetry::Horizontal,
            1 => Symmetry::Vertical,
            _ => Symmetry::None,
        },
        palette,
    );
    let icon = Identicon::with_config(IdentityDigest::from_seed(seed), config);
    let edge = u32::from(size % 64 + 1);
    let thumbnail = flags & 32 != 0;
    let layout = if thumbnail {
        Layout::for_thumbnail(edge, config.profile)
    } else {
        Layout::new(edge, u32::from(margin % 12))
    };
    let Ok(layout) = layout else {
        return;
    };
    let Ok(renderer) = Renderer::new(&icon, layout) else {
        return;
    };
    let mut image = vec![0xa5; renderer.rgb_len()];
    let mut scanline = vec![0; renderer.rgb_row_len()];
    let end = image.len() - 1;
    assert!(renderer.render_rgb_into(&mut image[..end]).is_err());
    assert!(image.iter().all(|&byte| byte == 0xa5));
    renderer.render_rgb_into(&mut image).unwrap();
    assert_eq!(renderer.render_rgb().unwrap(), image);
    let y = usize::from(flags) % edge as usize;
    renderer.render_rgb_row(y, &mut scanline).unwrap();
    assert_eq!(
        scanline,
        image.chunks_exact(renderer.rgb_row_len()).nth(y).unwrap()
    );

    let grid = icon.pattern().grid();
    let edge = edge as usize;
    let pitch = (edge - 2 * layout.margin() as usize) / grid;
    let origin = if thumbnail {
        layout.margin() as usize
    } else {
        (edge - grid * pitch) / 2
    };
    let span = if thumbnail {
        edge - 2 * origin
    } else {
        grid * pitch
    };
    let cell = |pos: usize| (2 * (pos - origin) + 1) * grid / (2 * span);
    for (index, pixel) in image.chunks_exact(3).enumerate() {
        let (x, y) = (index % edge, index / edge);
        let filled = x >= origin
            && y >= origin
            && x < origin + span
            && y < origin + span
            && icon.pattern().is_filled(cell(y), cell(x));
        let expected = if filled {
            icon.color()
        } else {
            icon.background()
        };
        assert_eq!(pixel, &expected);
    }

    let stride = renderer.rgba_row_len() + usize::from(flags % 9);
    let mut rgba = vec![0xa5; stride * edge];
    renderer.render_rgba_strided(stride, &mut rgba).unwrap();
    let mut rgba_row = vec![0; renderer.rgba_row_len()];
    renderer.render_rgba_row(y, &mut rgba_row).unwrap();
    assert_eq!(rgba_row, rgba[y * stride..y * stride + rgba_row.len()]);
    for (row, rgb) in rgba
        .chunks_exact(stride)
        .zip(image.chunks_exact(renderer.rgb_row_len()))
    {
        for (pixel, expected) in row[..renderer.rgba_row_len()]
            .chunks_exact(4)
            .zip(rgb.chunks_exact(3))
        {
            assert_eq!(&pixel[..3], expected);
            assert_eq!(pixel[3], 255);
        }
        assert!(
            row[renderer.rgba_row_len()..]
                .iter()
                .all(|&byte| byte == 0xa5)
        );
    }

    let row_len = renderer.indexed_row_len();
    let stride = row_len + usize::from(flags % 7);
    let mut indexed = vec![0xa5; stride * edge];
    renderer
        .render_indexed_strided(stride, &mut indexed)
        .unwrap();
    let mut packed = vec![0; row_len];
    renderer.render_indexed_row(y, &mut packed).unwrap();
    assert_eq!(packed, indexed[y * stride..y * stride + row_len]);
    for (row, rgb) in indexed
        .chunks_exact(stride)
        .zip(image.chunks_exact(renderer.rgb_row_len()))
    {
        for x in 0..row_len * 8 {
            let bit = row[x / 8] & (0x80 >> (x % 8)) != 0;
            if x < edge {
                assert_eq!(bit, rgb[x * 3..x * 3 + 3] == icon.color());
            } else {
                assert!(!bit);
            }
        }
        assert!(row[row_len..].iter().all(|&byte| byte == 0xa5));
    }

    if flags & 8 == 0 {
        let mut svg = String::new();
        renderer.write_svg(&mut svg).unwrap();
        assert!(svg.ends_with("</svg>"));
    } else {
        let format = if flags & 16 == 0 {
            PngFormat::Rgb8
        } else {
            PngFormat::Indexed1
        };
        let bytes = renderer.to_png(format).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut decoded = vec![0; renderer.rgb_len()];
        let frame = reader.next_frame(&mut decoded).unwrap();
        assert_eq!(frame.buffer_size(), image.len());
        assert_eq!(decoded, image);
    }
});
