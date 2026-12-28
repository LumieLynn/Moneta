mod aerial;
mod dynamic;
mod events;
mod live;
mod photos;

pub use dynamic::Schedule;
pub use events::{Events, Subscription, subscribe, track_settings};
pub use live::Live;

use super::Inputs;
use crate::native::{NativeBuffer, WallpaperOptions, moneta_dark, moneta_wallpaper};
use moneta_colours::Mode;
use std::{
    ffi::{CStr, CString},
    path::PathBuf,
    ptr::NonNull,
};

pub fn appearance() -> Option<Mode> {
    Some(if unsafe { moneta_dark() } {
        Mode::Dark
    } else {
        Mode::Light
    })
}

fn wallpaper_support() -> Result<PathBuf, String> {
    Ok(crate::paths::home()?.join("Library/Application Support/com.apple.wallpaper"))
}

pub fn wallpaper(inputs: &mut Inputs) -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStrExt;

    let support = wallpaper_support()?;
    let index = support.join("Store/Index.plist");
    let name = CString::new(index.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let mut options = WallpaperOptions::default();
    let buffer = NonNull::new(unsafe { moneta_wallpaper(name.as_ptr(), &mut options) }.cast())
        .map(NativeBuffer)
        .ok_or(
            "macOS did not expose a single wallpaper file. Specify an image with --image PATH",
        )?;
    let bytes = unsafe { CStr::from_ptr(buffer.0.as_ptr().cast()) }.to_bytes();
    if options.aerial {
        let id = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        return aerial::resolve(&support, id, options.dark, options.portrait);
    }
    let path = PathBuf::from(std::ffi::OsStr::from_bytes(bytes));
    if options.shuffle {
        return photos::current(inputs, &path);
    }
    Ok(path)
}
