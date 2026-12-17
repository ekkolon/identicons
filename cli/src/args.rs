use std::{ffi::OsString, path::PathBuf};

use clap::{ArgGroup, CommandFactory, Parser, ValueEnum, error::ErrorKind};
use identicons::{Palette, PngCompression, PngFormat, Symmetry, VisualProfile};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Source {
    Id(u64),
    Seed(String),
    File(PathBuf),
    Stdin(u64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(super) enum Format {
    #[default]
    Png,
    #[value(name = "png-indexed")]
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
    pub(super) min_pattern_bits: Option<usize>,
    pub(super) symmetry: Option<Symmetry>,
    pub(super) theme: Option<Palette<'static>>,
    pub(super) foreground: Option<Vec<[u8; 3]>>,
    pub(super) background: Option<[u8; 3]>,
    pub(super) namespace: Option<String>,
    pub(super) edge: Option<u32>,
    pub(super) margin: Option<u32>,
    pub(super) thumbnail: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Metadata {
    Text,
    Json,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Args {
    pub(super) source: Source,
    pub(super) output: Option<PathBuf>,
    pub(super) metadata: Option<Metadata>,
    pub(super) in_place: bool,
    pub(super) force: bool,
    pub(super) options: Options,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Compression {
    Fast,
    Compact,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Profile {
    Avatar,
    Dense,
    /// Chunky silhouette with fine detail (125 bits mirrored).
    Blocks,
    /// Flat 5 × 5 grid (only 15 bits mirrored, frequent repeats).
    Classic,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Axis {
    Horizontal,
    Vertical,
    None,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Debug)]
struct Foreground(Vec<[u8; 3]>);

#[derive(Debug, Parser)]
#[command(
    name = "identicon",
    version,
    about = "Generate deterministic identicons offline",
    group(ArgGroup::new("source").required(true).args(["user_id", "seed", "seed_file", "stdin_bytes"]))
)]
struct Cli {
    /// Unsigned numeric identifier (canonical decimal representation).
    #[arg(value_name = "USER_ID", value_parser = user_id)]
    user_id: Option<u64>,

    /// Hash arbitrary UTF-8 text.
    #[arg(long, value_name = "TEXT")]
    seed: Option<String>,

    /// Stream bytes from a regular file.
    #[arg(long, value_name = "PATH")]
    seed_file: Option<PathBuf>,

    /// Read exactly this many seed bytes from stdin, then require EOF.
    #[arg(long, value_name = "BYTES")]
    stdin_bytes: Option<u64>,

    /// Output path; '-' writes to stdout (default: input ID or identicon).
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Output format (default: png).
    #[arg(long, value_enum)]
    format: Option<Format>,

    /// PNG compression (default: fast).
    #[arg(long, value_enum)]
    compression: Option<Compression>,

    /// Allow replacement of an existing regular output file.
    #[arg(long, conflicts_with = "in_place")]
    force: bool,

    /// Write directly to a named output file, allowing truncation.
    #[arg(long)]
    in_place: bool,

    /// Visual profile (default: avatar).
    #[arg(long, value_enum)]
    profile: Option<Profile>,

    /// Require this many pattern bits before blank handling, excluding colour (max 512).
    #[arg(long)]
    min_pattern_bits: Option<usize>,

    /// Pattern symmetry (default: horizontal).
    #[arg(long, value_enum)]
    symmetry: Option<Axis>,

    /// Colour theme (default: light).
    #[arg(long, value_enum)]
    theme: Option<Theme>,

    /// Custom foreground palette as comma-separated hex RGB colours.
    #[arg(long, value_name = "RGB[,RGB...]", value_parser = parse_foreground)]
    foreground: Option<Foreground>,

    /// Custom background as hex RGB.
    #[arg(long, value_name = "RGB", value_parser = parse_background)]
    background: Option<[u8; 3]>,

    /// Application namespace (empty by default).
    #[arg(long, value_name = "TEXT")]
    namespace: Option<String>,

    /// Square edge length in pixels (default: 420).
    #[arg(long, value_name = "PX")]
    size: Option<u32>,

    /// Fit the grid to a narrow border by rounding cell boundaries.
    #[arg(long, conflicts_with = "margin")]
    thumbnail: bool,

    /// Minimum margin in pixels (scaled by default).
    #[arg(long, value_name = "PX")]
    margin: Option<u32>,

    #[command(flatten)]
    metadata: MetadataArgs,
}

#[derive(Debug, clap::Args)]
struct MetadataArgs {
    /// Print identity, colour and grid; write an image only with -o.
    #[arg(long)]
    info: bool,

    /// Print versioned JSON metadata; write an image only with -o.
    #[arg(long, conflicts_with = "info")]
    info_json: bool,
}

pub(super) fn parse(args: impl Iterator<Item = OsString>) -> Result<Args, clap::Error> {
    let cli = Cli::try_parse_from(core::iter::once(OsString::from("identicon")).chain(args))?;
    let conflict = |message: &str| Cli::command().error(ErrorKind::ArgumentConflict, message);
    let source = match (cli.user_id, cli.seed, cli.seed_file, cli.stdin_bytes) {
        (Some(id), None, None, None) => Source::Id(id),
        (None, Some(seed), None, None) => Source::Seed(seed),
        (None, None, Some(path), None) => Source::File(path),
        (None, None, None, Some(length)) => Source::Stdin(length),
        _ => return Err(conflict("provide exactly one input source")),
    };
    if cli.compression.is_some() && cli.format == Some(Format::Svg) {
        return Err(conflict("--compression applies to PNG output"));
    }
    let stdout = cli
        .output
        .as_deref()
        .is_some_and(|path| path.as_os_str() == "-");
    let metadata = match (cli.metadata.info, cli.metadata.info_json) {
        (true, false) => Some(Metadata::Text),
        (false, true) => Some(Metadata::Json),
        (false, false) => None,
        (true, true) => return Err(conflict("choose one metadata format")),
    };
    let info = metadata.is_some();
    if cli.in_place && (stdout || (info && cli.output.is_none())) {
        return Err(conflict("--in-place requires a file output"));
    }
    if cli.force && (stdout || (info && cli.output.is_none())) {
        return Err(conflict("--force requires a file output"));
    }
    if info && stdout {
        return Err(conflict("metadata output and '-o -' both want stdout"));
    }
    Ok(Args {
        source,
        output: cli.output,
        metadata,
        in_place: cli.in_place,
        force: cli.force,
        options: Options {
            format: cli.format,
            compression: cli.compression.map(|value| match value {
                Compression::Fast => PngCompression::Fast,
                Compression::Compact => PngCompression::Compact,
            }),
            profile: cli.profile.map(|value| match value {
                Profile::Avatar => VisualProfile::AvatarV1,
                Profile::Dense => VisualProfile::DenseV1,
                Profile::Blocks => VisualProfile::BlocksV1,
                Profile::Classic => VisualProfile::ClassicV1,
            }),
            min_pattern_bits: cli.min_pattern_bits,
            symmetry: cli.symmetry.map(|value| match value {
                Axis::Horizontal => Symmetry::Horizontal,
                Axis::Vertical => Symmetry::Vertical,
                Axis::None => Symmetry::None,
            }),
            theme: cli.theme.map(|value| match value {
                Theme::Light => Palette::LIGHT,
                Theme::Dark => Palette::DARK,
            }),
            foreground: cli.foreground.map(|value| value.0),
            background: cli.background,
            namespace: cli.namespace,
            edge: cli.size,
            margin: cli.margin,
            thumbnail: cli.thumbnail,
        },
    })
}

fn user_id(value: &str) -> Result<u64, String> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("expected an unsigned decimal user ID".into());
    }
    value
        .parse()
        .map_err(|_| "user ID does not fit in 64 bits".into())
}

fn parse_foreground(value: &str) -> Result<Foreground, String> {
    foreground(value).map(Foreground)
}

fn parse_background(value: &str) -> Result<[u8; 3], String> {
    rgb("--background", value)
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
