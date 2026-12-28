use crate::{
    cli::{Preference, Source},
    desktop::{self, Inputs},
    media, paths,
};
use moneta_colours::{self as palette, Analysis, Mode, Palette};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(PartialEq, Eq)]
struct ImageKey {
    path: PathBuf,
    device: u64,
    inode: u64,
    modified: (i64, i64),
    changed: (i64, i64),
    length: u64,
}

impl ImageKey {
    fn read(path: &Path) -> Result<Self, String> {
        let m = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !m.is_file() {
            return Err(format!("{}: expected an image file", path.display()));
        }
        Ok(Self {
            path: path.to_owned(),
            device: m.dev(),
            inode: m.ino(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
            length: m.len(),
        })
    }
}

struct CachedImage {
    key: ImageKey,
    #[cfg(target_os = "macos")]
    schedule: desktop::Schedule,
    decoded: Option<(usize, Analysis)>,
}

#[derive(Default)]
pub struct Cache {
    image: Option<CachedImage>,
    #[cfg(target_os = "macos")]
    live: desktop::Live,
    dynamic: Option<(u32, String, Mode, Palette)>,
}

impl Cache {
    fn analyse(&mut self, path: &Path) -> Result<Analysis, String> {
        let key = ImageKey::read(path)?;
        if self.image.as_ref().is_none_or(|image| image.key != key) {
            self.image = Some(CachedImage {
                key,
                #[cfg(target_os = "macos")]
                schedule: desktop::Schedule::read(path)?,
                decoded: None,
            });
        }
        let image = self.image.as_mut().unwrap();
        #[cfg(target_os = "macos")]
        let frame = image.schedule.current();
        #[cfg(not(target_os = "macos"))]
        let frame = 0;
        if let Some((previous, analysis)) = image.decoded
            && previous == frame
        {
            return Ok(analysis);
        }
        let analysis = media::analyse(path, frame)?;
        if ImageKey::read(path)? != image.key {
            return Err(format!("{} changed while decoding", path.display()));
        }
        image.decoded = Some((frame, analysis));
        Ok(analysis)
    }
}

impl Source {
    pub fn validate(&self) -> Result<(), String> {
        if self.style.as_deref() == Some("dynamic-black") && self.mode == Some(Preference::Light) {
            return Err("dynamic-black requires dark mode".into());
        }
        if let Some(id) = &self.preset
            && !palette::presets().any(|(key, _)| key == id)
        {
            return Err(format!("unknown preset {id:?}, see moneta list"));
        }
        if self.scheme_file.is_some()
            && matches!(self.mode, Some(Preference::System | Preference::Auto))
        {
            return Err("a fixed scheme file accepts --mode dark or --mode light".into());
        }
        Ok(())
    }

    pub fn use_wallpaper(&self) -> bool {
        self.image.is_none()
            && self.seed.is_none()
            && self.preset.is_none()
            && self.scheme_file.is_none()
    }

    pub fn use_appearance(&self) -> bool {
        // macOS can change the artwork independently of the palette mode.
        #[cfg(target_os = "macos")]
        if self.use_wallpaper()
            || self
                .image
                .as_deref()
                .is_some_and(desktop::Schedule::supports)
        {
            return true;
        }
        self.preset.is_none()
            && self.scheme_file.is_none()
            && self.style.as_deref() != Some("dynamic-black")
            && self.mode.unwrap_or(Preference::System) == Preference::System
    }

    fn analysis(&self, inputs: &mut Inputs, cache: &mut Cache) -> Result<Analysis, String> {
        if let Some(seed) = self.seed {
            return Ok(Analysis::seed(seed));
        }
        #[cfg(target_os = "macos")]
        if self.live {
            return cache.live.analyse();
        }
        let path = match &self.image {
            Some(path) => paths::absolute(path)?,
            None => desktop::wallpaper(inputs)?,
        };
        inputs.track(&path)?;
        cache.analyse(&path)
    }

    pub fn palette(&self, inputs: &mut Inputs, cache: &mut Cache) -> Result<Palette, String> {
        if let Some(id) = &self.preset {
            return Palette::preset(id);
        }
        if let Some(path) = &self.scheme_file {
            let path = paths::absolute(path)?;
            inputs.track(&path)?;
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("custom");
            let mode = if self.mode == Some(Preference::Light) {
                Mode::Light
            } else {
                Mode::Dark
            };
            return Palette::from_text(name, "custom", mode, &paths::read(&path)?)
                .map_err(|e| format!("{}: {e}", path.display()));
        }
        let analysis = self.analysis(inputs, cache)?;
        let style = self.style.as_deref().unwrap_or("dynamic");
        let flavour = self
            .flavour
            .as_deref()
            .filter(|f| *f != "auto")
            .unwrap_or_else(|| analysis.flavour());
        let mode = match self.mode.unwrap_or(Preference::System) {
            _ if style == "dynamic-black" => Mode::Dark,
            Preference::Light => Mode::Light,
            Preference::Dark => Mode::Dark,
            Preference::Auto => analysis.mode(),
            Preference::System => desktop::appearance().unwrap_or_else(|| analysis.mode()),
        };
        if let Some((previous, kind, appearance, palette)) = &cache.dynamic
            && *previous == analysis.seed
            && kind == flavour
            && *appearance == mode
        {
            return Ok(palette.clone());
        }
        let palette = Palette::dynamic(style, flavour, mode, analysis.seed)?;
        cache.dynamic = Some((analysis.seed, flavour.to_owned(), mode, palette.clone()));
        Ok(palette)
    }
}
