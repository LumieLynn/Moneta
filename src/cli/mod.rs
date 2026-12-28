mod args;
#[cfg(target_os = "macos")]
mod launch_agent;

pub use args::{Locations, Preference, Render, Source};

use crate::{
    desktop::{self, Inputs},
    paths, render, watch,
};
use clap::{Args, Parser, Subcommand};
use moneta_colours as palette;
use std::{
    io::{self, Write},
    path::PathBuf,
};

const PATHS: &str = "Read ~/.config/moneta/templates/ recursively. Write scheme.json, sequences.txt
and each rendered relative path under ~/.local/state/moneta/.
XDG_CONFIG_HOME and XDG_STATE_HOME override the base directories.
Use 'moneta paths' to see the resolved files.";

#[derive(Parser)]
#[command(
    version,
    about = "Generate Caelestia palettes and render text templates",
    after_help = PATHS
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render the palette, terminal sequences and all templates once
    #[command(after_help = PATHS)]
    Apply(Render),
    /// Start a background watcher for desktop and file events
    #[command(
        args_conflicts_with_subcommands = true,
        long_about = "Start a background watcher for desktop and file events. Returns after the first render. Diagnostics go to .watch/watch.log under the output directory. Use 'moneta watch status' to see the PID and 'moneta watch stop' to shut down.",
        after_help = PATHS
    )]
    Watch(Watch),
    /// Print a palette as JSON to stdout
    Palette(Source),
    /// Show the template root and all input/output paths without writing files
    #[command(after_help = PATHS)]
    Paths(Locations),
    /// Print the wallpaper file used for colours, including a resolved system preview
    Wallpaper,
    /// Print the detected system appearance
    Appearance,
    /// List styles, dynamic flavours and built-in presets
    List,
    /// Print a login LaunchAgent plist for watch
    #[cfg(target_os = "macos")]
    #[command(after_help = PATHS)]
    LaunchAgent(Render),
}

#[derive(Args)]
struct Watch {
    #[command(subcommand)]
    action: Option<WatchAction>,
    /// Stay attached to this terminal (also used by launchd)
    #[arg(long, short = 'f')]
    foreground: bool,
    #[command(flatten)]
    render: Render,
}

#[derive(Subcommand)]
enum WatchAction {
    /// Show the watcher's PID, output directory and log path
    Status(WatchTarget),
    /// Stop the watcher after any pending output writes finish
    Stop(WatchTarget),
}

#[derive(Args)]
struct WatchTarget {
    /// Select the same output directory used to start the watcher
    #[arg(long, value_name = "DIR")]
    output: Option<PathBuf>,
}

pub fn run() -> Result<(), String> {
    let command = Cli::parse().command;
    let mut inputs = Inputs::default();
    let result = match command {
        Command::Apply(options) => return render::apply_once(options),
        Command::Watch(options) => match options.action {
            Some(WatchAction::Status(target)) => {
                watch::status(&paths::output_dir(target.output.as_deref())?)?
            }
            Some(WatchAction::Stop(target)) => {
                watch::stop(&paths::output_dir(target.output.as_deref())?)?
            }
            None if options.foreground => return watch::run(options.render),
            None => watch::start(options.render)?,
        },
        Command::Palette(source) => {
            source.validate()?;
            let palette = source.palette(&mut inputs, &mut Default::default())?;
            render::scheme_json(&palette)
        }
        Command::Paths(locations) => {
            let layout = locations.layout()?;
            let mappings = layout.mappings(&mut inputs)?;
            layout.describe(&mappings)
        }
        Command::Wallpaper => {
            let path = desktop::wallpaper(&mut inputs)?;
            let mut stdout = io::stdout().lock();
            return stdout
                .write_all(path.as_os_str().as_encoded_bytes())
                .and_then(|_| stdout.write_all(b"\n"))
                .map_err(|e| e.to_string());
        }
        Command::Appearance => format!(
            "{}\n",
            desktop::appearance()
                .ok_or("system appearance unavailable")?
                .name()
        ),
        Command::List => format!(
            "Styles\n  {}\nFlavours\n  {}\nPresets\n  {}\n",
            palette::STYLES.join("\n  "),
            palette::VARIANTS.join("\n  "),
            palette::presets()
                .map(|(id, _)| id)
                .collect::<Vec<_>>()
                .join("\n  ")
        ),
        #[cfg(target_os = "macos")]
        Command::LaunchAgent(options) => launch_agent::plist(options)?,
    };
    match io::stdout().write_all(result.as_bytes()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}
