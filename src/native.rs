//! Bindings to the Objective-C files in native/. NativeBuffer owns the
//! malloc-allocated strings and pixels returned by the macOS bridge.
use std::{
    ffi::{c_char, c_int, c_void},
    ptr::NonNull,
};

#[derive(Default)]
#[repr(C)]
pub(super) struct WallpaperOptions {
    pub aerial: bool,
    pub portrait: bool,
    pub dark: bool,
    pub shuffle: bool,
}

unsafe extern "C" {
    pub(super) fn moneta_image(
        path: *const c_char,
        frame: usize,
        width: *mut c_int,
        height: *mut c_int,
        frames: *mut c_int,
    ) -> *mut u8;
    fn moneta_free(ptr: *mut c_void);
    pub(super) fn moneta_wallpaper(
        index: *const c_char,
        options: *mut WallpaperOptions,
    ) -> *mut c_char;
    pub(super) fn moneta_dark() -> bool;
    pub(super) fn moneta_read_preferences(path: *const c_char);
    pub(super) fn moneta_subscribe(wallpaper: bool);
    pub(super) fn moneta_observe(path: *const c_char) -> *mut c_void;
    pub(super) fn moneta_unobserve(token: *mut c_void);
    pub(super) fn moneta_wait();
    pub(super) fn moneta_live_create() -> *mut c_void;
    pub(super) fn moneta_live_read(
        stream: *mut c_void,
        pixels: *mut *const [u8; 4],
        count: *mut usize,
    ) -> *mut c_char;
    pub(super) fn moneta_live_destroy(stream: *mut c_void);

    pub(super) fn moneta_schedule(path: *const c_char, count: *mut usize) -> *mut c_char;
    pub(super) fn moneta_day_clock(seconds: *mut f64) -> f64;
    pub(super) fn moneta_wake_at(deadline: f64);

    pub(super) fn moneta_photo_catalog(path: *const c_char) -> *mut c_char;
}

pub(super) struct NativeBuffer(pub NonNull<u8>);

impl Drop for NativeBuffer {
    fn drop(&mut self) {
        unsafe { moneta_free(self.0.as_ptr().cast()) };
    }
}
