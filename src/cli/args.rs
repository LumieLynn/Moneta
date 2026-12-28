use crate::paths;
use clap::{Args, ValueEnum};
use moneta_colours::{self as palette, STYLES, VARIANTS};
use std::{ffi::OsString, path::PathBuf};

#[derive(Args)]
pub struct Render {
    #[command(flatten)]
    pub source: Source,
    #[command(flatten)]
    pub locations: Locations,
    /// Override the iconTheme variable (default Papirus-Dark or Papirus-Light)
    #[arg(long, value_name = "NAME")]
    pub icon_theme: Option<String>,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum Preference {
    System,
    Auto,
    Light,
    Dark,
}

#[derive(Args)]
pub struct Source {
    /// Capture motion in the primary display's wallpaper window (requires Screen Recording)
    #[cfg(target_os = "macos")]
    #[arg(
        long,
        group = "input",
        long_help = "Capture a shareable wallpaper window on the primary display (macOS 12.3+, requires Screen Recording). The default file-based input supports built-in wallpapers and local Photos shuffle. Run 'moneta wallpaper' to see the selected file."
    )]
    pub live: bool,
    /// Read a wallpaper file instead of the desktop wallpaper
    #[arg(long, value_name = "PATH", group = "input")]
    pub image: Option<PathBuf>,
    /// Generate from an RGB colour, e.g. '#2962ff'
    #[arg(long, value_name = "RRGGBB", group = "input", value_parser = palette::parse_colour)]
    pub seed: Option<u32>,
    /// Use an embedded palette with its own mode (see moneta list)
    #[arg(
        long,
        value_name = "NAME/FLAVOUR/MODE",
        group = "input",
        conflicts_with_all = ["mode", "style", "flavour"]
    )]
    pub preset: Option<String>,
    /// Read a Caelestia role/hex table (default dark)
    #[arg(long, value_name = "PATH", group = "input", conflicts_with_all = ["style", "flavour"])]
    pub scheme_file: Option<PathBuf>,
    /// Dynamic style (default dynamic, dynamic-black always uses dark)
    #[arg(long, value_parser = STYLES)]
    pub style: Option<String>,
    /// Dynamic flavour (default auto)
    #[arg(
        long,
        value_parser = clap::builder::PossibleValuesParser::new(std::iter::once("auto").chain(VARIANTS))
    )]
    pub flavour: Option<String>,
    /// System (default) follows desktop appearance, including macOS Auto and temporary overrides. Auto uses image or seed brightness
    #[arg(long, value_enum)]
    pub mode: Option<Preference>,
}

#[derive(Args, Debug)]
pub struct Locations {
    /// Read this directory recursively, or use an explicit Caelestia JSON mapping file
    #[arg(
        long,
        value_name = "DIR|FILE",
        long_help = "Read UTF-8 templates recursively from DIR (default ~/.config/moneta/templates) or use a Caelestia JSON mapping FILE. Relative from paths use the mapping's directory and relative to paths use HOME."
    )]
    pub templates: Option<PathBuf>,
    /// Destination for scheme.json, sequences.txt and the rendered directory tree
    #[arg(
        long,
        value_name = "DIR",
        long_help = "Write scheme.json, sequences.txt and rendered templates to DIR (default ~/.local/state/moneta). Preserves relative template paths. Explicit JSON mappings specify their own destinations."
    )]
    pub output: Option<PathBuf>,
}

impl Render {
    pub fn into_watch_args(self) -> Result<Vec<OsString>, String> {
        let layout = self.locations.layout()?;
        let mut args = vec!["watch".into(), "--foreground".into()];
        // launchd and detached workers start outside the caller's directory.
        let source = self.source;
        #[cfg(target_os = "macos")]
        if source.live {
            args.push("--live".into());
        }
        for (flag, path) in [
            ("--image", source.image),
            ("--scheme-file", source.scheme_file),
        ] {
            if let Some(path) = path {
                args.extend([flag.into(), paths::absolute(&path)?.into_os_string()]);
            }
        }
        let mode = source
            .mode
            .and_then(|mode| mode.to_possible_value())
            .map(|value| value.get_name().to_owned());
        for (flag, value) in [
            (
                "--seed",
                source
                    .seed
                    .map(|colour| format!("{:06x}", colour & 0xffffff)),
            ),
            ("--preset", source.preset),
            ("--style", source.style),
            ("--flavour", source.flavour),
            ("--mode", mode),
            ("--icon-theme", self.icon_theme),
        ] {
            if let Some(value) = value {
                args.push(format!("{flag}={value}").into());
            }
        }
        if self.locations.templates.is_some() {
            args.extend(["--templates".into(), layout.templates.into_os_string()]);
        }
        args.extend(["--output".into(), layout.output.into_os_string()]);
        Ok(args)
    }
}
