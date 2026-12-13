//! Generate deterministic GitHub-inspired identicons offline.

#![forbid(unsafe_code)]

use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use identicons::{Identicon, Layout, Palette, PngOptions, Renderer, VisualConfig};

#[path = "cli/args.rs"]
mod args;
#[path = "cli/output.rs"]
mod output;
#[path = "cli/seed.rs"]
mod seed;

use args::{Args, Format, Parsed, Source, parse};

const USAGE: &str = "\
identicons - deterministic binary identicon generator (offline)

USAGE:
    identicons <USER_ID> [-o <FILE>|-]
    identicons --seed <TEXT> [-o <FILE>|-]
    identicons --seed-file <PATH> [-o <FILE>|-]
    identicons <USER_ID> --info

ARGS:
    <USER_ID>            Unsigned numeric identifier (canonical decimal representation).

OPTIONS:
        --seed <TEXT>    Hash arbitrary UTF-8 text instead of a numeric id
        --seed-file <PATH> Stream bytes from a regular file
    -o, --output <FILE>  Output path; '-' writes to stdout
                         [default: <USER_ID> or identicons, with the format extension]
        --format <TYPE>  png (default), png-indexed, or svg
        --compression <MODE> fast (default) or compact for PNG
        --in-place       Write directly to a named output file
        --profile <NAME> avatar (default) or dense
        --symmetry <AXIS> horizontal (default), vertical, or none
        --theme <NAME>   light (default) or dark
        --foreground <RGB[,RGB...]> Custom foreground palette as comma-separated hex colours
        --background <RGB> Custom background as hex
        --namespace <TEXT> Application namespace, empty by default
        --size <PX>      Square edge length, default 420
        --margin <PX>    Minimum margin, scaled with size by default
        --info           Print SHA3-512 identity digest, colour and grid to stdout; writes no image
                         unless -o is also given
    -h, --help           Print this help
    -V, --version        Print version

EXIT CODES:
    0 success, 1 runtime error (I/O), 2 usage error
";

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
    let config = VisualConfig {
        profile,
        symmetry: options.symmetry.unwrap_or_default(),
        palette,
    };

    let edge = options.edge.unwrap_or_else(|| Layout::default().edge());
    let layout = match options.margin {
        Some(margin) => Layout::new(edge, margin),
        None => Layout::for_profile(edge, profile),
    }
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
            .write_png_with_options(
                &mut output,
                PngOptions {
                    format,
                    compression,
                },
            )
            .map_err(|err| err.to_string())?;
    } else {
        write!(output, "{}", renderer.svg()).map_err(|err| err.to_string())?;
    }
    output.flush().map_err(|err| err.to_string())
}

fn run(args: &Args, icon: &Identicon, renderer: &Renderer<'_>) -> Result<(), String> {
    if args.info {
        let [r, g, b] = icon.color();
        write!(
            io::stdout().lock(),
            "sha3-512 {}\ncolor  #{r:02x}{g:02x}{b:02x}\ngrid\n{}",
            icon.identity(),
            icon.grid_ascii()
        )
        .map_err(|err| err.to_string())?;
        if args.output.is_none() {
            return Ok(());
        }
    }

    let format = args.options.format.unwrap_or_default();
    let compression = args.options.compression.unwrap_or_default();
    if args
        .output
        .as_deref()
        .is_some_and(|path| path.as_os_str() == "-")
    {
        let stdout = io::stdout();
        if format.png().is_some() && stdout.is_terminal() {
            return Err("refusing to write a PNG to a terminal; redirect or use -o <FILE>".into());
        }
        return write_image(renderer, format, compression, BufWriter::new(stdout.lock()));
    }

    let default_name;
    let path = if let Some(path) = args.output.as_deref() {
        path
    } else {
        let extension = format.extension();
        default_name = match &args.source {
            Source::Id(id) => format!("{id}.{extension}"),
            Source::Seed(_) | Source::File(_) => format!("identicons.{extension}"),
        };
        Path::new(&default_name)
    };
    output::write_file(path, args.in_place, |file| {
        write_image(renderer, format, compression, BufWriter::new(file))
    })
    .map_err(|err| format!("{}: {err}", path.display()))
}

fn fail(code: u8, msg: &str) -> ExitCode {
    eprintln!("identicons: {msg}");
    ExitCode::from(code)
}

fn write_text(text: &str) -> ExitCode {
    match io::stdout().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => fail(1, &err.to_string()),
    }
}

fn main() -> ExitCode {
    match parse(std::env::args_os().skip(1)) {
        Ok(Parsed::Help) => write_text(USAGE),
        Ok(Parsed::Version) => write_text(concat!("identicons ", env!("CARGO_PKG_VERSION"), "\n")),
        Ok(Parsed::Run(args)) => {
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
        Err(err) => fail(2, &err),
    }
}
