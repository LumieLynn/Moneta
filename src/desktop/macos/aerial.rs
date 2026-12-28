use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const RESOURCES: &str =
    "/System/Library/ExtensionKit/Extensions/WallpaperAerialsExtension.appex/Contents/Resources";
const LEGACY: &str = "/Library/Application Support/com.apple.idleassetsd/Customer";

#[derive(Deserialize)]
struct Catalog {
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    id: String,
    #[serde(default)]
    subcategories: Vec<String>,
    variant: Option<Variant>,
}

#[derive(Deserialize)]
struct Variant {
    appearance: String,
    orientation: String,
}

impl Catalog {
    fn read(path: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(path).ok()?).ok()
    }

    // A dynamic choice refers to a subcategory. Ordinary subcategories also
    // have many assets, but only dynamic members declare a display variant.
    fn variant(&self, id: &str, dark: bool, portrait: bool) -> Option<&str> {
        let appearance = if dark { "dark" } else { "light" };
        let orientation = if portrait { "portrait" } else { "landscape" };
        self.assets.iter().find_map(|asset| {
            let variant = asset.variant.as_ref()?;
            (variant.appearance == appearance
                && variant.orientation == orientation
                && asset
                    .subcategories
                    .iter()
                    .any(|group| group.eq_ignore_ascii_case(id)))
            .then_some(asset.id.as_str())
        })
    }
}

fn asset_path(support: &Path, id: &str) -> Option<PathBuf> {
    // IDs from a downloaded catalog must stay inside the asset directories.
    if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return None;
    }
    let preview = format!("{id}.png");
    let movie = format!("{id}.mov");
    let legacy = Path::new(LEGACY);
    [
        support.join("aerials/thumbnails").join(&preview),
        Path::new(RESOURCES).join(&preview),
        legacy.join("aerials/thumbnails").join(&preview),
        support.join("aerials/videos").join(&movie),
        legacy.join("aerials/videos").join(&movie),
        legacy.join("4KSDR240FPS").join(&movie),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

pub(super) fn resolve(
    support: &Path,
    id: &str,
    dark: bool,
    portrait: bool,
) -> Result<PathBuf, String> {
    static SYSTEM: OnceLock<Option<Catalog>> = OnceLock::new();
    let system = SYSTEM.get_or_init(|| Catalog::read(&Path::new(RESOURCES).join("entries.json")));
    // A group can have its own gallery preview showing both appearances.
    // Prefer an individual variant even when that preview exists.
    let local = Catalog::read(&support.join("aerials/manifest/entries.json"));
    [local.as_ref(), system.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|catalog| catalog.variant(id, dark, portrait))
        .find_map(|member| asset_path(support, member))
        .or_else(|| asset_path(support, id))
        .ok_or_else(|| {
            format!("macOS aerial {id} has no matching local preview or video. Check the wallpaper download in System Settings.")
        })
}

#[cfg(test)]
#[path = "../../../tests/unit/macos/aerial.rs"]
mod tests;
