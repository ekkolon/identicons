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

    let config = VisualConfig {
        profile: if flags & 1 == 0 {
            VisualProfile::AvatarV1
        } else {
            VisualProfile::DenseV1
        },
        symmetry: match (flags >> 1) & 3 {
            0 => Symmetry::Horizontal,
            1 => Symmetry::Vertical,
            _ => Symmetry::None,
        },
        palette,
    };
    let icon = Identicon::with_config(IdentityDigest::from_seed(seed), config);
    let edge = u32::from(size % 64 + 1);
    let Ok(layout) = Layout::new(edge, u32::from(margin % 12)) else {
        return;
    };
    let Ok(renderer) = Renderer::new(&icon, layout) else {
        return;
    };
    let mut image = vec![0; renderer.rgb_len()];
    let mut scanline = vec![0; renderer.rgb_row_len()];
    let end = image.len() - 1;
    assert!(renderer.render_rgb_into(&mut image[..end]).is_err());
    renderer.render_rgb_into(&mut image).unwrap();
    assert_eq!(renderer.render_rgb().unwrap(), image);
    let y = usize::from(flags) % edge as usize;
    renderer.render_rgb_row(y, &mut scanline).unwrap();
    assert_eq!(
        scanline,
        image.chunks_exact(renderer.rgb_row_len()).nth(y).unwrap()
    );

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
        renderer
            .write_png_with_format(std::io::sink(), format)
            .unwrap();
    }
});
