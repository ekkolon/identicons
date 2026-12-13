//! `identicon` — generate GitHub identicons offline, byte-identical to github.com.

#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use identicon::Identicon;

const USAGE: &str = "\
identicon - GitHub identicon generator (byte-exact, offline)

USAGE:
    identicon <USER_ID> [-o <FILE>|-]
    identicon --seed <TEXT> [-o <FILE>|-]
    identicon <USER_ID> --info

ARGS:
    <USER_ID>            GitHub NUMERIC user id (e.g. 583231 for @octocat).
                         GitHub hashes the id, not the login.

OPTIONS:
        --seed <TEXT>    Hash arbitrary UTF-8 text instead of a user id
                         (same pipeline; not something GitHub itself does)
    -o, --output <FILE>  Output path; '-' writes the PNG to stdout
                         [default: <USER_ID>.png, or identicon.png for --seed]
        --info           Print md5, colour and grid to stdout; writes no image
                         unless -o is also given
    -h, --help           Print this help
    -V, --version        Print version

EXIT CODES:
    0 success, 1 runtime error (I/O), 2 usage error

Look up an id:  curl -sI https://github.com/<login>.png | grep -i '^location'
                (the /u/<id> in the redirect target)
";

enum Source {
    Id(u64),
    Seed(String),
}

struct Args {
    source: Source,
    output: Option<String>,
    info: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    Run {
        id: Option<u64>,
        seed: Option<String>,
        output: Option<String>,
        info: bool,
    },
    Text(&'static str),
}

fn parse<I: Iterator<Item = String>>(mut it: I) -> Result<Parsed, String> {
    let (mut id, mut seed, mut output, mut info) =
        (None::<u64>, None::<String>, None::<String>, false);
    while let Some(arg) = it.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_owned(), Some(v.to_owned())),
            _ => (arg.clone(), None),
        };
        let mut value = |name: &str| -> Result<String, String> {
            inline
                .clone()
                .or_else(|| it.next())
                .ok_or_else(|| format!("{name} requires a value"))
        };
        match flag.as_str() {
            "-h" | "--help" => return Ok(Parsed::Text(USAGE)),
            "-V" | "--version" => {
                return Ok(Parsed::Text(concat!(
                    "identicon ",
                    env!("CARGO_PKG_VERSION"),
                    "\n"
                )))
            }
            "--info" => info = true,
            "-o" | "--output" => output = Some(value("--output")?),
            "--seed" => seed = Some(value("--seed")?),
            f if f.starts_with('-') && f != "-" => return Err(format!("unknown option '{f}'")),
            _ => {
                if id.is_some() {
                    return Err("only one <USER_ID> may be given".into());
                }
                if arg.is_empty() || !arg.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(format!(
                        "'{arg}' is not a numeric user id (GitHub hashes the id, not the login)"
                    ));
                }
                id = Some(
                    arg.parse()
                        .map_err(|_| format!("user id '{arg}' does not fit in 64 bits"))?,
                );
            }
        }
    }
    Ok(Parsed::Run {
        id,
        seed,
        output,
        info,
    })
}

fn validate(
    id: Option<u64>,
    seed: Option<String>,
    output: Option<String>,
    info: bool,
) -> Result<Args, String> {
    let source = match (id, seed) {
        (Some(_), Some(_)) => return Err("<USER_ID> and --seed are mutually exclusive".into()),
        (Some(id), None) => Source::Id(id),
        (None, Some(s)) => Source::Seed(s),
        (None, None) => return Err("missing <USER_ID> (see --help)".into()),
    };
    if info && output.as_deref() == Some("-") {
        return Err("--info and '-o -' both want stdout".into());
    }
    Ok(Args {
        source,
        output,
        info,
    })
}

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
            "md5    {}\ncolor  #{r:02x}{g:02x}{b:02x}\ngrid\n{}",
            icon.digest_hex(),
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
        Some("-") => {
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
            let path = PathBuf::from(other.unwrap_or(&default_name));
            let file = File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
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

fn main() -> ExitCode {
    match parse(std::env::args().skip(1)) {
        Ok(Parsed::Text(t)) => match io::stdout().write_all(t.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(1, &e.to_string()),
        },
        Ok(Parsed::Run {
            id,
            seed,
            output,
            info,
        }) => match validate(id, seed, output, info) {
            Ok(args) => match run(&args) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => fail(1, &e),
            },
            Err(e) => fail(2, &e),
        },
        Err(e) => fail(2, &e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Parsed, String> {
        parse(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn parses_id_and_output_forms() {
        let want = Ok(Parsed::Run {
            id: Some(7),
            seed: None,
            output: Some("x.png".into()),
            info: false,
        });
        assert_eq!(p(&["7", "-o", "x.png"]), want);
        assert_eq!(p(&["--output=x.png", "7"]), want);
        assert_eq!(p(&["-o", "x.png", "007"]), want); // canonicalised: ids are numbers
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            &["octocat"][..],
            &["-5"],
            &["1", "2"],
            &["--nope"],
            &["-o"],
            &["+1"],
            &[""],
        ] {
            assert!(p(bad).is_err(), "{bad:?} should be rejected");
        }
        assert!(p(&["18446744073709551616"]).is_err()); // u64::MAX + 1
        assert!(p(&["18446744073709551615"]).is_ok());
    }

    #[test]
    fn validation_conflicts() {
        assert!(validate(Some(1), Some("x".into()), None, false).is_err());
        assert!(validate(None, None, None, false).is_err());
        assert!(validate(Some(1), None, Some("-".into()), true).is_err());
        assert!(validate(Some(1), None, Some("-".into()), false).is_ok());
    }
}
