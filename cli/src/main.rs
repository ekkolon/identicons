//! Generate deterministic GitHub-inspired identicons offline.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use identicons::{Identicon, IdentityDigest, Layout, Palette, PngOptions, Renderer, VisualConfig};

mod args;
mod output;
mod seed;

use args::{Args, Format, Metadata, Source, parse};

fn prepare(args: &Args) -> Result<(VisualConfig<'_>, Layout), String> {
    let options = &args.options;
    let profile = options.profile.unwrap_or_default();
    let theme = options.theme.unwrap_or(Palette::LIGHT);
    let palette = match (&options.foreground, options.background) {
        (None, None) => theme,
        (colors, background) => Palette::new(
            colors.as_deref().unwrap_or_else(|| theme.colors()),
            background.unwrap_or_else(|| theme.background()),
        )
        .map_err(|err| err.to_string())?,
    };
    let config = VisualConfig::new(profile, options.symmetry.unwrap_or_default(), palette);

    if let Some(minimum) = options.min_pattern_bits {
        if config.require_pattern_bits(minimum).is_none() {
            let available = config.capacity().pattern_bits.min(512);
            return Err(format!(
                "requested at least {minimum} pattern bits, configuration provides {available}"
            ));
        }
    }

    let edge = options.edge.unwrap_or_else(|| Layout::default().edge());
    let layout = match options.margin {
        Some(margin) => Layout::new(edge, margin),
        None if options.thumbnail => Layout::for_thumbnail(edge, profile),
        None => Layout::for_profile(edge, profile),
    }
    .map_err(|err| err.to_string())?;
    layout
        .validate_for(profile)
        .map_err(|err| err.to_string())?;
    Ok((config, layout))
}

fn write_image(
    renderer: &Renderer<'_>,
    format: Format,
    compression: identicons::PngCompression,
    mut output: impl Write,
) -> Result<(), String> {
    if let Some(format) = format.png() {
        renderer
            .write_png_with_options(&mut output, PngOptions::new(format, compression))
            .map_err(|err| err.to_string())?;
    } else {
        write!(output, "{}", renderer.svg()).map_err(|err| err.to_string())?;
    }
    output.flush().map_err(|err| err.to_string())
}

fn destination(args: &Args, format: Format) -> Option<Cow<'_, std::path::Path>> {
    if let Some(path) = args.output.as_deref() {
        return Some(Cow::Borrowed(path));
    }
    if args.metadata.is_some() {
        return None;
    }
    let extension = format.extension();
    let name = match &args.source {
        Source::Id(id) => format!("{id}.{extension}"),
        Source::Seed(_) | Source::File(_) | Source::Stdin(_) => format!("identicon.{extension}"),
    };
    Some(Cow::Owned(PathBuf::from(name)))
}

// All JSON string fields are fixed ASCII, hexadecimal or pattern symbols.
// No user-controlled text is interpolated into this serialization.
fn write_metadata(
    mut output: impl Write,
    icon: &Identicon,
    renderer: &Renderer<'_>,
    metadata: Metadata,
) -> io::Result<()> {
    let [r, g, b] = icon.color();
    if metadata == Metadata::Json {
        let [br, bg, bb] = icon.background();
        write!(
            output,
            "{{\"schema_version\":1,\"identity_format\":\"{}\",\"digest\":\"{}\",\
             \"foreground\":\"#{r:02x}{g:02x}{b:02x}\",\
             \"background\":\"#{br:02x}{bg:02x}{bb:02x}\",\"edge\":{},\"grid\":[",
            IdentityDigest::FORMAT,
            icon.identity(),
            renderer.edge()
        )?;
        let pattern = icon.pattern();
        for row in 0..pattern.grid() {
            if row != 0 {
                output.write_all(b",")?;
            }
            output.write_all(b"\"")?;
            for column in 0..pattern.grid() {
                output.write_all(if pattern.is_filled(row, column) {
                    b"#"
                } else {
                    b"."
                })?;
            }
            output.write_all(b"\"")?;
        }
        output.write_all(b"]}\n")?;
    } else {
        write!(
            output,
            "sha3-512 {}\ncolor  #{r:02x}{g:02x}{b:02x}\ngrid\n{}",
            icon.identity(),
            icon.grid_ascii()
        )?;
    }
    output.flush()
}

fn run(args: &Args, icon: &Identicon, renderer: &Renderer<'_>) -> Result<(), String> {
    let format = args.options.format.unwrap_or_default();
    let path = destination(args, format);
    if let (Source::File(input), Some(output)) = (&args.source, path.as_deref()) {
        if output.as_os_str() != "-" {
            output::check_distinct(input, output)
                .map_err(|err| format!("{}: {err}", output.display()))?;
        }
    }
    if let Some(path) = path.as_deref() {
        let compression = args.options.compression.unwrap_or_default();
        if path.as_os_str() == "-" {
            let stdout = io::stdout();
            if format.png().is_some() && stdout.is_terminal() {
                return Err(
                    "refusing to write a PNG to a terminal; redirect or use -o <FILE>".into(),
                );
            }
            return write_image(renderer, format, compression, BufWriter::new(stdout.lock()));
        }

        output::write_file(path, args.in_place, args.force, |file| {
            write_image(renderer, format, compression, BufWriter::new(file))
        })
        .map_err(|err| format!("{}: {err}", path.display()))?;
    }
    // Do not emit successful metadata for a failed image publication.
    if let Some(metadata) = args.metadata {
        write_metadata(io::stdout().lock(), icon, renderer, metadata)
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn fail(code: u8, msg: &str) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "identicon: {msg}");
    ExitCode::from(code)
}

fn main() -> ExitCode {
    let args = match parse(std::env::args_os().skip(1)) {
        Ok(args) => args,
        Err(err) => err.exit(),
    };
    let (config, layout) = match prepare(&args) {
        Ok(prepared) => prepared,
        Err(err) => return fail(2, &err),
    };
    let namespace = args.options.namespace.as_deref().unwrap_or_default();
    let identity = match seed::identity(&args.source, namespace.as_bytes()) {
        Ok(identity) => identity,
        Err(err) => return fail(1, &err),
    };
    let icon = Identicon::with_config(identity, config);
    let renderer = match Renderer::new(&icon, layout) {
        Ok(renderer) => renderer,
        Err(err) => return fail(2, &err.to_string()),
    };
    match run(&args, &icon, &renderer) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => fail(1, &err),
    }
}
