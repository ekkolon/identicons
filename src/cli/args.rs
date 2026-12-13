use std::{ffi::OsString, path::PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Source {
    Id(u64),
    Seed(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Args {
    pub(super) source: Source,
    pub(super) output: Option<PathBuf>,
    pub(super) info: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Parsed {
    Run(Args),
    Help,
    Version,
}

pub(super) fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Parsed, String> {
    let (mut source, mut output, mut info) = (None, None, false);
    while let Some(argument) = args.next() {
        let text = argument
            .to_str()
            .ok_or("option or seed must be valid UTF-8")?;
        let (flag, inline) = text
            .split_once('=')
            .filter(|(flag, _)| flag.starts_with("--"))
            .map_or((text, None), |(flag, value)| (flag, Some(value)));

        let mut value = || {
            inline
                .map(OsString::from)
                .or_else(|| args.next())
                .ok_or_else(|| format!("{flag} requires a value"))
        };

        match (flag, inline) {
            ("-h" | "--help", None) => return Ok(Parsed::Help),
            ("-V" | "--version", None) => return Ok(Parsed::Version),
            ("--info", None) => info = true,
            ("-o" | "--output", _) => {
                if output.is_some() {
                    return Err("only one output path may be given".into());
                }
                output = Some(PathBuf::from(value()?));
            }
            ("--seed", _) => {
                if source.is_some() {
                    return Err("only one seed or numeric user ID may be given".into());
                }
                source = Some(Source::Seed(
                    value()?
                        .into_string()
                        .map_err(|_| "--seed requires UTF-8 text")?,
                ));
            }
            (option, _) if option.starts_with('-') => {
                return Err(format!("unknown option '{text}'"));
            }
            _ => {
                if source.is_some() {
                    return Err("only one seed or numeric user ID may be given".into());
                }
                if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(format!("'{text}' is not a numeric user id"));
                }
                source =
                    Some(Source::Id(text.parse().map_err(|_| {
                        format!("user id '{text}' does not fit in 64 bits")
                    })?));
            }
        }
    }

    let source = source.ok_or("missing <USER_ID> or --seed (see --help)")?;
    if info
        && output
            .as_deref()
            .is_some_and(|path| path.as_os_str() == "-")
    {
        return Err("--info and '-o -' both want stdout".into());
    }
    Ok(Parsed::Run(Args {
        source,
        output,
        info,
    }))
}
