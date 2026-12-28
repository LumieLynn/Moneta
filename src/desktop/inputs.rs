use super::{Events, Subscription};
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

// A rename can put a different file at the same path. Kernel subscriptions
// follow the old inode, so only reuse them while the identity still matches.
type FileId = (u64, u64);

/// Records render dependencies. Only a running watcher subscribes to their events.
#[derive(Default)]
pub struct Inputs {
    paths: HashSet<PathBuf>,
    active: HashSet<FileId>,
    subscriptions: HashMap<FileId, Subscription>,
    events: Option<Events>,
}

impl Inputs {
    pub fn watching() -> Result<Self, String> {
        Ok(Self {
            events: Some(Events::new()?),
            ..Self::default()
        })
    }

    pub fn paths(&self) -> &HashSet<PathBuf> {
        &self.paths
    }

    // Arm the subscription before reading each input, including its nearest
    // existing ancestor when a file or an entire directory has disappeared.
    pub fn track(&mut self, path: &Path) -> Result<(), String> {
        self.paths.insert(path.to_owned());
        if self.events.is_some()
            && path.is_symlink()
            && let Some(parent) = path.parent()
        {
            // Replacing a symlink does not modify its target.
            self.observe(parent)?;
        }
        self.observe(path)
    }

    fn observe(&mut self, path: &Path) -> Result<(), String> {
        let Some(events) = &mut self.events else {
            return Ok(());
        };
        for candidate in path.ancestors() {
            let Ok(metadata) = fs::metadata(candidate) else {
                continue;
            };
            let id = (metadata.dev(), metadata.ino());
            if let Entry::Vacant(entry) = self.subscriptions.entry(id) {
                match events.add(candidate) {
                    Ok(subscription) => entry.insert(subscription),
                    Err(_) if !candidate.exists() => continue,
                    Err(error) => {
                        return Err(format!("cannot watch {}: {error}", candidate.display()));
                    }
                };
            }
            self.active.insert(id);
            return Ok(());
        }
        Err(format!("no accessible parent for {}", path.display()))
    }

    pub fn wait(&mut self) -> Result<(), String> {
        // Keep live descriptors armed during rendering and while waiting.
        self.subscriptions.retain(|id, _| self.active.contains(id));
        self.active.clear();
        self.paths.clear();
        self.events.as_mut().unwrap().wait()
    }
}
