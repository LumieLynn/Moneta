use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask, Watches};
use std::path::Path;

pub struct Subscription {
    watches: Watches,
    descriptor: WatchDescriptor,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        // The kernel may already have removed the watch on unlink.
        let _ = self.watches.remove(self.descriptor.clone());
    }
}

pub struct Events(Inotify);

impl Events {
    pub fn new() -> Result<Self, String> {
        Inotify::init().map(Self).map_err(|e| e.to_string())
    }

    pub fn add(&mut self, path: &Path) -> Result<Subscription, String> {
        let mask = WatchMask::CLOSE_WRITE
            | WatchMask::ATTRIB
            | WatchMask::CREATE
            | WatchMask::DELETE
            | WatchMask::DELETE_SELF
            | WatchMask::MOVE_SELF
            | WatchMask::MOVED_FROM
            | WatchMask::MOVED_TO;
        let mut watches = self.0.watches();
        let descriptor = watches.add(path, mask).map_err(|e| e.to_string())?;
        Ok(Subscription {
            watches,
            descriptor,
        })
    }

    pub fn wait(&mut self) -> Result<(), String> {
        let mut buffer = [0; 16 * 1024];
        loop {
            let mut events = match self.0.read_events_blocking(&mut buffer) {
                Ok(events) => events,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.to_string()),
            };
            // Removing our own stale watches emits IGNORED.
            if events.any(|event| !event.mask.contains(EventMask::IGNORED)) {
                return Ok(());
            }
        }
    }
}
