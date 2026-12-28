mod cli;
mod desktop;
mod media;
#[cfg(target_os = "macos")]
mod native;
mod paths;
mod render;
mod source;
mod watch;

use std::process::ExitCode;

fn main() -> ExitCode {
    match cli::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("moneta: {message}");
            ExitCode::FAILURE
        }
    }
}
