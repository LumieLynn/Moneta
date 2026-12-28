use crate::native::{NativeBuffer, moneta_dark, moneta_day_clock, moneta_schedule, moneta_wake_at};
use serde_json::Value;
use std::{
    ffi::{CStr, CString},
    path::Path,
    ptr::NonNull,
};

const DAY: f64 = 86_400.0;

#[derive(Default)]
pub struct Schedule {
    light: usize,
    dark: usize,
    // Local wall-clock seconds and the corresponding ImageIO frame.
    changes: Vec<(f64, usize)>,
}

impl Schedule {
    pub fn supports(path: &Path) -> bool {
        let ext = path.extension().unwrap_or_default();
        ext.eq_ignore_ascii_case("heic") || ext.eq_ignore_ascii_case("heif")
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        if !Self::supports(path) {
            return Ok(Self::default());
        }
        let filename = CString::new(path.as_os_str().as_encoded_bytes())
            .map_err(|_| "image path contains a NUL")?;
        let mut count = 0;
        let data = unsafe { moneta_schedule(filename.as_ptr(), &mut count) };
        let Some(buffer) = NonNull::new(data.cast()).map(NativeBuffer) else {
            return Ok(Self::default());
        };
        let bytes = unsafe { CStr::from_ptr(buffer.0.as_ptr().cast()) }.to_bytes();
        Ok(serde_json::from_slice(bytes)
            .map(|metadata| Self::parse(&metadata, count))
            .unwrap_or_default())
    }

    fn parse(metadata: &Value, count: usize) -> Self {
        let index = |value: &Value| usize::try_from(value.as_u64()?).ok().filter(|&i| i < count);
        let appearance = metadata.get("ap").unwrap_or(metadata);
        let light = index(&appearance["l"]).unwrap_or(0);
        let dark = index(&appearance["d"]).unwrap_or(light);
        let mut changes: Vec<_> = metadata["ti"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let fraction = entry["t"].as_f64()?;
                let frame = index(&entry["i"])?;
                (0.0..1.0)
                    .contains(&fraction)
                    .then_some((fraction * DAY, frame))
            })
            .collect();
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self {
            light,
            dark,
            changes,
        }
    }

    fn at(&self, seconds: f64) -> (usize, f64) {
        // Before today's first change the previous day's final frame is still active.
        let next = self.changes.partition_point(|&(time, _)| time <= seconds);
        let current = if next == 0 {
            self.changes.len() - 1
        } else {
            next - 1
        };
        let deadline = self
            .changes
            .get(next)
            .map_or(self.changes[0].0 + DAY, |&(time, _)| time);
        (self.changes[current].1, deadline)
    }

    pub fn current(&self) -> usize {
        if self.changes.is_empty() {
            unsafe { moneta_wake_at(0.0) };
            return if self.light != self.dark && unsafe { moneta_dark() } {
                self.dark
            } else {
                self.light
            };
        }
        let mut seconds = 0.0;
        let start = unsafe { moneta_day_clock(&mut seconds) };
        let (frame, next) = self.at(seconds);
        unsafe { moneta_wake_at(start + next) };
        frame
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/macos/dynamic.rs"]
mod tests;
