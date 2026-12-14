//! Isolated operations for external memory and allocation measurement.

use std::{hint::black_box, io};

use identicons::{Layout, PngFormat, Renderer, VisualConfig, VisualProfile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).filter(|arg| arg != "--bench");
    let Some(operation) = args.next() else {
        return Ok(());
    };
    let edge: u32 = args.next().ok_or("missing edge")?.parse()?;
    let profile = match args.next().as_deref() {
        Some("avatar") => VisualProfile::AvatarV1,
        Some("dense") => VisualProfile::DenseV1,
        _ => return Err("expected avatar or dense".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let config = VisualConfig::default().with_profile(profile);
    let icon = config.derive(b"benchmark", black_box(b"alice"));
    let renderer = Renderer::new(&icon, Layout::for_profile(edge, profile)?)?;
    match operation.as_str() {
        "derive" => {
            black_box(config.derive(b"benchmark", black_box(b"bob")));
        }
        "rgb" => {
            black_box(renderer.render_rgb()?);
        }
        "rgba" => {
            let mut output = vec![0; renderer.rgba_len()];
            renderer.render_rgba_into(&mut output)?;
            black_box(output);
        }
        "indexed" => {
            let mut output = vec![0; renderer.indexed_len()];
            renderer.render_indexed_into(&mut output)?;
            black_box(output);
        }
        "png-rgb" => renderer.write_png_with_format(io::sink(), PngFormat::Rgb8)?,
        "png-indexed" => renderer.write_png_with_format(io::sink(), PngFormat::Indexed1)?,
        "png-collected" => {
            black_box(renderer.to_png(PngFormat::Indexed1)?);
        }
        "svg" => {
            let mut output = String::new();
            renderer.write_svg(&mut output)?;
            black_box(output);
        }
        _ => return Err("unknown operation".into()),
    }
    Ok(())
}
