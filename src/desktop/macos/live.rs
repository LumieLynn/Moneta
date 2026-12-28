use crate::native::{NativeBuffer, moneta_live_create, moneta_live_destroy, moneta_live_read};
use moneta_colours::Analysis;
use std::{
    ffi::{CStr, c_void},
    ptr::NonNull,
};

#[derive(Default)]
pub struct Live {
    stream: Option<NonNull<c_void>>,
    previous: Option<Analysis>,
}

impl Live {
    pub fn analyse(&mut self) -> Result<Analysis, String> {
        if self.stream.is_none() {
            self.stream = NonNull::new(unsafe { moneta_live_create() });
        }
        let stream = self.stream.ok_or("--live requires macOS 12.3 or later")?;
        let mut pixels = std::ptr::null();
        let mut count = 0;
        let error = unsafe { moneta_live_read(stream.as_ptr(), &mut pixels, &mut count) };
        if let Some(buffer) = NonNull::new(error.cast()).map(NativeBuffer) {
            let message = unsafe { CStr::from_ptr(buffer.0.as_ptr().cast()) };
            return Err(message.to_string_lossy().into_owned());
        }
        if !pixels.is_null() && count > 0 {
            // The main queue owns the packed RGBA frame until the next run loop turn.
            let frame = unsafe { std::slice::from_raw_parts(pixels, count) };
            self.previous = Some(Analysis::analyse_rgba(frame)?);
        }
        self.previous
            .ok_or_else(|| "no usable wallpaper frame".into())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if let Some(stream) = self.stream {
            unsafe { moneta_live_destroy(stream.as_ptr()) };
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/macos/live.rs"]
mod tests;
