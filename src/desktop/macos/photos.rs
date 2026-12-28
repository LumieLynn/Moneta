use crate::{
    desktop::Inputs,
    native::{NativeBuffer, moneta_photo_catalog},
};
use serde::Deserialize;
use std::{
    ffi::{CStr, CString},
    fs,
    path::{Path, PathBuf},
    ptr::NonNull,
    time::{Duration, SystemTime},
};

#[derive(Deserialize)]
struct Photo {
    original: PathBuf,
    preview: PathBuf,
}

fn catalog(path: &Path) -> Result<Vec<Photo>, String> {
    let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    let buffer = NonNull::new(unsafe { moneta_photo_catalog(name.as_ptr()) }.cast())
        .map(NativeBuffer)
        .ok_or(
            "macOS Photos shuffle catalog unavailable. Open Wallpaper settings to refresh it.",
        )?;
    let bytes = unsafe { CStr::from_ptr(buffer.0.as_ptr().cast()) }.to_bytes();
    serde_json::from_slice(bytes).map_err(|e| format!("invalid Photos wallpaper catalog: {e}"))
}

// WallpaperImageExtension reads the visible original, then preloads the next
// image in the same transition. Only consider accesses to this shuffle's assets.
fn visible(mut reads: Vec<(SystemTime, PathBuf)>) -> Option<PathBuf> {
    reads.sort_unstable_by_key(|(time, _)| *time);
    let (latest, preview) = reads.pop()?;
    if let Some((previous, current)) = reads.pop() {
        let gap = latest.duration_since(previous).ok()?;
        if gap.is_zero() {
            return None;
        }
        if gap <= Duration::from_secs(1) {
            return Some(current);
        }
    }
    Some(preview)
}

pub(super) fn current(inputs: &mut Inputs, path: &Path) -> Result<PathBuf, String> {
    inputs.track(path)?;
    let mut reads = Vec::new();
    for photo in catalog(path)? {
        // Decoding the original would change its access time and trigger a
        // feedback loop. The Photos preview is a separate local derivative.
        inputs.track(&photo.original)?;
        if let Ok(accessed) = fs::metadata(&photo.original).and_then(|m| m.accessed()) {
            reads.push((accessed, photo.preview));
        }
    }
    if reads.is_empty() {
        return Err("Photos shuffle has no accessible local originals and previews".into());
    }
    visible(reads)
        .ok_or_else(|| "Photos shuffle has no distinct access times for the current image".into())
}

#[cfg(test)]
#[path = "../../../tests/unit/macos/photos.rs"]
mod tests;
