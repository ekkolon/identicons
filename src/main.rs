//! Generate deterministic GitHub-inspired identicons offline.

#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use identicon::Identicon;

#[path = "cli/args.rs"]
mod args;

use args::{Args, Parsed, Source, parse};

const USAGE: &str = "\
identicon - deterministic binary identicon generator (offline)

USAGE:
    identicon <USER_ID> [-o <FILE>|-]
    identicon --seed <TEXT> [-o <FILE>|-]
    identicon <USER_ID> --info

ARGS:
    <USER_ID>            Unsigned numeric identifier (canonical decimal representation).

OPTIONS:
        --seed <TEXT>    Hash arbitrary UTF-8 text instead of a numeric id
    -o, --output <FILE>  Output path; '-' writes the PNG to stdout
                         [default: <USER_ID>.png, or identicon.png for --seed]
        --info           Print SHA3-512 identity digest, colour and grid to stdout; writes no image
                         unless -o is also given
    -h, --help           Print this help
    -V, --version        Print version

EXIT CODES:
    0 success, 1 runtime error (I/O), 2 usage error
";

fn run(args: &Args) -> Result<(), String> {
    let (icon, default_name) = match &args.source {
        Source::Id(id) => (Identicon::from_user_id(*id), format!("{id}.png")),
        Source::Seed(s) => (
            Identicon::from_seed(s.as_bytes()),
            "identicon.png".to_owned(),
        ),
    };

    if args.info {
        let [r, g, b] = icon.color();
        let text = format!(
            "sha3-512 {}\ncolor  #{r:02x}{g:02x}{b:02x}\ngrid\n{}",
            icon.identity(),
            icon.grid_ascii()
        );
        io::stdout()
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())?;
        if args.output.is_none() {
            return Ok(());
        }
    }

    match args.output.as_deref() {
        Some(path) if path.as_os_str() == "-" => {
            let stdout = io::stdout();
            if stdout.is_terminal() {
                return Err(
                    "refusing to write a PNG to a terminal; redirect or use -o <FILE>".into(),
                );
            }
            let mut w = BufWriter::new(stdout.lock());
            icon.write_png(&mut w).map_err(|e| e.to_string())?;
            w.flush().map_err(|e| e.to_string())
        }
        other => {
            let path = other.unwrap_or_else(|| Path::new(&default_name));
            let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut w = BufWriter::new(file);
            icon.write_png(&mut w)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            w.flush().map_err(|e| format!("{}: {e}", path.display()))
        }
    }
}

fn fail(code: u8, msg: &str) -> ExitCode {
    eprintln!("identicon: {msg}");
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
        Ok(Parsed::Version) => write_text(concat!("identicon ", env!("CARGO_PKG_VERSION"), "\n")),
        Ok(Parsed::Run(args)) => match run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => fail(1, &err),
        },
        Err(err) => fail(2, &err),
    }
}
