//! Generate native-resolution contact sheets for the stable visual formats.

use std::{env, fs, io::BufWriter, path::PathBuf};

use identicons::{
    Identicon, IdentityDigest, Layout, Palette, Renderer, VisualConfig, VisualProfile,
};

const WIDTH: usize = 1320;
const GAP: usize = 12;
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 420];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("target/contact-sheets"), PathBuf::from);
    fs::create_dir_all(&output)?;
    for (profile, name) in [
        (VisualProfile::AvatarV1, "avatar"),
        (VisualProfile::DenseV1, "dense"),
    ] {
        for (palette, theme) in [(Palette::LIGHT, "light"), (Palette::DARK, "dark")] {
            let config = VisualConfig {
                profile,
                palette,
                ..VisualConfig::default()
            };
            let sizes: Vec<_> = SIZES
                .into_iter()
                .filter(|&edge| edge as usize >= profile.grid())
                .collect();
            let height = sizes.iter().map(|&edge| edge as usize + GAP).sum::<usize>() + GAP;
            let surface = if theme == "light" { [207; 3] } else { [46; 3] };
            let mut canvas = surface.repeat(WIDTH * height);
            let mut top = GAP;
            for edge in sizes {
                let edge_len = edge as usize;
                let stride = edge_len + GAP;
                let count = ((WIDTH - GAP) / stride).min(24);
                let min_margin = (edge - u32::try_from(profile.grid())?) / 2;
                let layout = Layout::new(edge, (edge / 14).min(min_margin))?;
                for column in 0..count {
                    let seed = column.to_string();
                    let identity =
                        IdentityDigest::in_namespace(b"identicons.contact-sheet", seed.as_bytes());
                    let icon = Identicon::with_config(identity, config);
                    let renderer = Renderer::new(&icon, layout)?;
                    let left = GAP + column * stride;
                    for row in 0..edge_len {
                        let start = ((top + row) * WIDTH + left) * 3;
                        renderer.render_rgb_row(
                            row,
                            &mut canvas[start..start + renderer.rgb_row_len()],
                        )?;
                    }
                }
                top += stride;
            }
            let file = fs::File::create(output.join(format!("{name}-{theme}.png")))?;
            let mut encoder = png::Encoder::new(
                BufWriter::new(file),
                u32::try_from(WIDTH)?,
                u32::try_from(height)?,
            );
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut png = encoder.write_header()?;
            png.write_image_data(&canvas)?;
            png.finish()?;
        }
    }
    Ok(())
}
