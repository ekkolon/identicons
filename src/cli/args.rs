use std::{ffi::OsString, path::PathBuf};

use identicons::{Palette, PngCompression, PngFormat, Symmetry, VisualProfile};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Source {
    Id(u64),
    Seed(String),
    File(PathBuf),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Format {
    #[default]
    Png,
    IndexedPng,
    Svg,
}

impl Format {
    pub(super) const fn extension(self) -> &'static str {
        match self {
            Self::Png | Self::IndexedPng => "png",
            Self::Svg => "svg",
        }
    }

    pub(super) const fn png(self) -> Option<PngFormat> {
        match self {
            Self::Png => Some(PngFormat::Rgb8),
            Self::IndexedPng => Some(PngFormat::Indexed1),
            Self::Svg => None,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Options {
    pub(super) format: Option<Format>,
    pub(super) compression: Option<PngCompression>,
    pub(super) profile: Option<VisualProfile>,
    pub(super) symmetry: Option<Symmetry>,
    pub(super) theme: Option<Palette<'static>>,
    pub(super) foreground: Option<Vec<[u8; 3]>>,
    pub(super) background: Option<[u8; 3]>,
    pub(super) namespace: Option<String>,
    pub(super) edge: Option<u32>,
    pub(super) margin: Option<u32>,
}

impl Options {
    fn set(
        &mut self,
        flag: &str,
        value: impl FnOnce() -> Result<OsString, String>,
    ) -> Result<(), String> {
        let text = || text_value(value()?, flag);
        match flag {
            "--format" => set(
                &mut self.format,
                flag,
                choice(
                    flag,
                    &text()?,
                    &[
                        ("png", Format::Png),
                        ("png-indexed", Format::IndexedPng),
                        ("svg", Format::Svg),
                    ],
                )?,
            ),
            "--compression" => set(
                &mut self.compression,
                flag,
                choice(
                    flag,
                    &text()?,
                    &[
                        ("fast", PngCompression::Fast),
                        ("compact", PngCompression::Compact),
                    ],
                )?,
            ),
            "--profile" => set(
                &mut self.profile,
                flag,
                choice(
                    flag,
                    &text()?,
                    &[
                        ("avatar", VisualProfile::AvatarV1),
                        ("dense", VisualProfile::DenseV1),
                    ],
                )?,
            ),
            "--symmetry" => set(
                &mut self.symmetry,
                flag,
                choice(
                    flag,
                    &text()?,
                    &[
                        ("horizontal", Symmetry::Horizontal),
                        ("vertical", Symmetry::Vertical),
                        ("none", Symmetry::None),
                    ],
                )?,
            ),
            "--theme" => set(
                &mut self.theme,
                flag,
                choice(
                    flag,
                    &text()?,
                    &[("light", Palette::LIGHT), ("dark", Palette::DARK)],
                )?,
            ),
            "--namespace" => set(&mut self.namespace, flag, text()?),
            "--size" => set(&mut self.edge, flag, pixels(flag, &text()?)?),
            "--margin" => set(&mut self.margin, flag, pixels(flag, &text()?)?),
            "--foreground" => set(&mut self.foreground, flag, foreground(&text()?)?),
            "--background" => set(&mut self.background, flag, rgb(flag, &text()?)?),
            _ => Err(format!("unknown option '{flag}'")),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Args {
    pub(super) source: Source,
    pub(super) output: Option<PathBuf>,
    pub(super) info: bool,
    pub(super) in_place: bool,
    pub(super) options: Options,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Parsed {
    Run(Args),
    Help,
    Version,
}

pub(super) fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Parsed, String> {
    let (mut source, mut output, mut info, mut in_place) = (None, None, false, false);
    let mut options = Options::default();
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
            ("--in-place", None) => in_place = true,
            ("-o" | "--output", _) => set(&mut output, "--output", PathBuf::from(value()?))?,
            ("--seed", _) => {
                let seed = text_value(value()?, flag)?;
                set(&mut source, "input source", Source::Seed(seed))?;
            }
            ("--seed-file", _) => {
                set(
                    &mut source,
                    "input source",
                    Source::File(PathBuf::from(value()?)),
                )?;
            }
            (option, _) if option.starts_with("--") => options.set(flag, value)?,
            (option, _) if option.starts_with('-') => {
                return Err(format!("unknown option '{text}'"));
            }
            _ => {
                if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(format!("'{text}' is not a numeric user id"));
                }
                let id = text
                    .parse()
                    .map_err(|_| format!("user id '{text}' does not fit in 64 bits"))?;
                set(&mut source, "input source", Source::Id(id))?;
            }
        }
    }

    let source = source.ok_or("missing <USER_ID>, --seed, or --seed-file (see --help)")?;
    if options.compression.is_some() && options.format == Some(Format::Svg) {
        return Err("--compression applies to PNG output".into());
    }
    if in_place
        && output
            .as_deref()
            .is_some_and(|path| path.as_os_str() == "-")
    {
        return Err("--in-place requires a file output".into());
    }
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
        in_place,
        options,
    }))
}

fn set<T>(slot: &mut Option<T>, option: &str, value: T) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("{option} may only be given once"));
    }
    *slot = Some(value);
    Ok(())
}

fn text_value(value: OsString, option: &str) -> Result<String, String> {
    value
        .into_string()
        .map_err(|_| format!("{option} requires UTF-8 text"))
}

fn pixels(option: &str, value: &str) -> Result<u32, String> {
    value
        .parse()
        .map_err(|_| format!("{option} requires an unsigned pixel count"))
}

fn choice<T: Copy>(option: &str, value: &str, values: &[(&str, T)]) -> Result<T, String> {
    values
        .iter()
        .find_map(|&(name, choice)| (name == value).then_some(choice))
        .ok_or_else(|| {
            let names = values
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", ");
            format!("{option} expects one of {names}, got '{value}'")
        })
}

fn foreground(value: &str) -> Result<Vec<[u8; 3]>, String> {
    let count = value.split(',').count();
    if !count.is_power_of_two() || count > 64 {
        return Err(
            "--foreground requires 1, 2, 4, 8, 16, 32, or 64 comma-separated colours".into(),
        );
    }
    value
        .split(',')
        .map(|color| rgb("--foreground", color))
        .collect()
}

fn rgb(option: &str, value: &str) -> Result<[u8; 3], String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "{option} expects an RGB colour as RRGGBB, got '{value}'"
        ));
    }
    let bytes = u32::from_str_radix(hex, 16)
        .map_err(|_| format!("{option} expects an RGB colour as RRGGBB, got '{value}'"))?
        .to_be_bytes();
    Ok([bytes[1], bytes[2], bytes[3]])
}
