mod inputs;
pub use inputs::Inputs;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::{Events, Subscription};
#[cfg(target_os = "macos")]
pub use macos::{Live, Schedule, appearance, subscribe, track_settings, wallpaper};

#[cfg(not(target_os = "macos"))]
mod linux;
#[cfg(not(target_os = "macos"))]
use linux::{Events, Subscription};
#[cfg(not(target_os = "macos"))]
pub use linux::{appearance, track_settings, wallpaper};
