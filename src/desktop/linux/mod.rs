mod events;

pub use events::{Events, Subscription};

use super::Inputs;
use crate::paths;
use moneta_colours::Mode;
use std::{path::PathBuf, process::Command};

fn gnome() -> bool {
    std::env::var_os("XDG_CURRENT_DESKTOP")
        .is_some_and(|desktop| desktop.to_string_lossy().to_lowercase().contains("gnome"))
}

pub fn appearance() -> Option<Mode> {
    if !gnome() {
        return None;
    }
    match settings("org.gnome.desktop.interface", "color-scheme")?.as_str() {
        "'prefer-dark'" => Some(Mode::Dark),
        "'prefer-light'" | "'default'" => Some(Mode::Light),
        _ => None,
    }
}

pub fn track_settings(
    inputs: &mut Inputs,
    wallpaper: bool,
    appearance: bool,
) -> Result<(), String> {
    if wallpaper {
        inputs.track(&paths::state_home()?.join("caelestia/wallpaper/path.txt"))?;
    }
    if (appearance || wallpaper) && gnome() {
        inputs.track(&paths::config_home()?.join("dconf/user"))?;
    }
    Ok(())
}

pub fn wallpaper(_inputs: &mut Inputs) -> Result<PathBuf, String> {
    let state = paths::state_home()?;
    if let Ok(contents) = std::fs::read_to_string(state.join("caelestia/wallpaper/path.txt")) {
        let path = PathBuf::from(contents.trim());
        if path.is_file() {
            return Ok(path);
        }
    }
    if gnome() {
        let dark = settings("org.gnome.desktop.interface", "color-scheme").as_deref()
            == Some("'prefer-dark'");
        let keys = if dark {
            ["picture-uri-dark", "picture-uri"]
        } else {
            ["picture-uri", "picture-uri-dark"]
        };
        for key in keys {
            if let Some(uri) = settings("org.gnome.desktop.background", key)
                && let Some(path) = file_uri(&uri)
                && path.is_file()
            {
                return Ok(path);
            }
        }
    }
    Err("no Caelestia or GNOME wallpaper found; supply --image PATH".into())
}

fn settings(schema: &str, key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn file_uri(gvariant: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;

    let quoted = gvariant
        .strip_prefix('\'')
        .and_then(|text| text.strip_suffix('\''))
        .or_else(|| {
            gvariant
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
        })?;
    let uri = quoted.strip_prefix("file://")?;
    let path = uri
        .strip_prefix("localhost/")
        .map_or_else(|| uri.to_owned(), |rest| format!("/{rest}"));
    if !path.starts_with('/') {
        return None;
    }
    let mut input = path.as_bytes().iter().copied();
    let mut output = Vec::new();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = char::from(input.next()?).to_digit(16)?;
            let low = char::from(input.next()?).to_digit(16)?;
            output.push((high * 16 + low) as u8);
        } else {
            output.push(byte);
        }
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(output)))
}
