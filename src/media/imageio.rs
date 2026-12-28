use super::{MAX_FRAMES, analyse_frames};
use crate::native::{NativeBuffer, moneta_image};
use moneta_colours::Analysis;
use std::{ffi::CString, path::Path, ptr::NonNull};

pub(super) fn decode(path: &Path, frame: usize) -> Result<Analysis, String> {
    let filename = CString::new(path.as_os_str().as_encoded_bytes())
        .map_err(|_| "image path contains a NUL")?;
    let (mut width, mut height, mut frames) = (0, 0, 0);
    let Some(buffer) = NonNull::new(unsafe {
        moneta_image(
            filename.as_ptr(),
            frame,
            &mut width,
            &mut height,
            &mut frames,
        )
    })
    .map(NativeBuffer) else {
        return Err(if frame == 0 {
            "unsupported or unreadable wallpaper file".into()
        } else {
            format!("could not decode dynamic wallpaper frame {frame}")
        });
    };
    let (w, h, frames) = (width as usize, height as usize, frames as usize);
    let frame_bytes = w
        .checked_mul(h)
        .and_then(|area| area.checked_mul(4))
        .filter(|&size| size > 0)
        .ok_or("invalid image dimensions")?;
    let used_frames = frames.min(MAX_FRAMES);
    if used_frames == 0 {
        return Err("empty image".into());
    }
    let bytes = frame_bytes
        .checked_mul(used_frames)
        .filter(|&size| size <= isize::MAX as usize)
        .ok_or("image is too large")?;
    // The native decoder supplies tightly packed RGBA frames.
    let rgba = unsafe { std::slice::from_raw_parts(buffer.0.as_ptr(), bytes) };
    analyse_frames(w, h, rgba.as_chunks::<4>().0.chunks_exact(w * h))
}
