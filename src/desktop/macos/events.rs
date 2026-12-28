use super::wallpaper_support;
use crate::{
    desktop::Inputs,
    native::{
        moneta_observe, moneta_read_preferences, moneta_subscribe, moneta_unobserve, moneta_wait,
    },
};
use std::{
    ffi::{CString, c_void},
    path::Path,
    ptr::NonNull,
};

pub fn track_settings(
    inputs: &mut Inputs,
    wallpaper: bool,
    appearance: bool,
) -> Result<(), String> {
    if appearance && let Ok(home) = crate::paths::home() {
        let directory = home.join("Library/Preferences");
        let preferences = directory.join(".GlobalPreferences.plist");
        // The native notification subscriptions also work without file access.
        if directory.is_dir() && inputs.track(&preferences).is_ok() {
            let path = CString::new(preferences.as_os_str().as_encoded_bytes())
                .map_err(|e| e.to_string())?;
            unsafe { moneta_read_preferences(path.as_ptr()) };
        }
    }
    if wallpaper {
        let support = wallpaper_support()?;
        let store = support.join("Store");
        inputs.track(&store)?;
        inputs.track(&store.join("Index.plist"))?;
        // The asset download can complete after the settings transaction.
        if support.join("aerials").is_dir() {
            for path in [
                "aerials/manifest/entries.json",
                "aerials/thumbnails",
                "aerials/videos",
            ] {
                inputs.track(&support.join(path))?;
            }
        }
    }
    Ok(())
}

pub fn subscribe(wallpaper: bool) {
    // The CLI owns the main thread for the lifetime of the watch command.
    unsafe { moneta_subscribe(wallpaper) };
}

pub struct Subscription(NonNull<c_void>);

impl Drop for Subscription {
    fn drop(&mut self) {
        // Each successful subscription transfers one retained token to Rust.
        unsafe { moneta_unobserve(self.0.as_ptr()) };
    }
}

pub struct Events;

impl Events {
    pub fn new() -> Result<Self, String> {
        Ok(Self)
    }

    pub fn add(&mut self, path: &Path) -> Result<Subscription, String> {
        let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
        let token = NonNull::new(unsafe { moneta_observe(name.as_ptr()) })
            .ok_or_else(|| std::io::Error::last_os_error().to_string())?;
        Ok(Subscription(token))
    }

    pub fn wait(&self) -> Result<(), String> {
        unsafe { moneta_wait() };
        Ok(())
    }
}
