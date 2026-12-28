mod daemon;

pub use daemon::{start, status, stop};

use crate::{
    cli::Render,
    desktop::{self, Inputs},
    render,
    source::Cache,
};
use daemon::Instance;
use std::io::{self, Write};

pub fn run(options: Render) -> Result<(), String> {
    options.source.validate()?;
    let layout = options.locations.layout()?;
    let instance = Instance::acquire(&layout.output)?;
    let mut cache = Cache::default();
    let wallpaper = options.source.use_wallpaper();
    let appearance = options.source.use_appearance();
    #[cfg(target_os = "macos")]
    if appearance {
        desktop::subscribe(wallpaper);
    }
    let mut inputs = Inputs::watching()?;
    let mut first = true;
    let mut last_error = None;
    loop {
        inputs.track(&instance.marker)?;
        if !instance.marker.try_exists().map_err(|e| e.to_string())? {
            return Ok(());
        }
        desktop::track_settings(&mut inputs, wallpaper, appearance)?;
        match render::apply(&options, &layout, &mut inputs, &mut cache, first) {
            Ok(()) => {
                if first {
                    // The detached launcher returns only after the first successful write.
                    writeln!(io::stdout().lock(), "watching (pid {})", std::process::id())
                        .map_err(|e| e.to_string())?;
                    first = false;
                }
                last_error = None;
            }
            Err(error) => {
                if first {
                    return Err(error);
                }
                if last_error.as_ref() != Some(&error) {
                    eprintln!("moneta: {error}\nwaiting for input changes");
                    last_error = Some(error);
                }
            }
        }
        inputs.wait()?;
    }
}
