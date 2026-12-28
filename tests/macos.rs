#![cfg(target_os = "macos")]

mod common;

use common::{moneta, success};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

#[test]
fn appearance_changes_wake_a_seed_watcher_and_follow_the_system_again() {
    let temp = tempdir().unwrap();
    let probe = temp.path().join("appearance");
    success(
        Command::new("clang")
            .args([
                "-fobjc-arc",
                "-fblocks",
                "-framework",
                "AppKit",
                "-framework",
                "CoreFoundation",
                "-Inative",
                "native/macos.m",
                "native/appearance.m",
                "tests/unit/macos/appearance.m",
                "-o",
            ])
            .arg(&probe)
            .output()
            .unwrap(),
    );
    success(Command::new(probe).output().unwrap());
}

#[test]
fn launchd_supervises_the_foreground_watcher() {
    let temp = tempdir().unwrap();
    let plist = success(
        moneta(temp.path())
            .args([
                "launch-agent",
                "--image",
                "my wallpaper.png",
                "--mode",
                "system",
            ])
            .output()
            .unwrap(),
    );
    assert!(plist.contains("<string>--foreground</string>"));
    assert!(plist.contains("/my wallpaper.png</string>"));
    assert!(plist.contains("<string>--mode=system</string>"));
}

#[test]
fn macos_resolves_an_aerial_choice_with_an_embedded_asset_id() {
    let temp = tempdir().unwrap();
    let support = temp
        .path()
        .join("Library/Application Support/com.apple.wallpaper");
    fs::create_dir_all(support.join("Store")).unwrap();
    fs::create_dir_all(support.join("aerials/thumbnails")).unwrap();
    // Configuration is a binary plist containing assetID, embedded as data in the store.
    let preview = support.join("aerials/thumbnails/11111111-1111-1111-1111-111111111111.png");
    fs::write(&preview, []).unwrap();
    fs::write(
        support.join("Store/Index.plist"),
        include_str!("fixtures/macos/aerial.plist"),
    )
    .unwrap();
    let resolved = success(moneta(temp.path()).arg("wallpaper").output().unwrap());
    assert_eq!(Path::new(resolved.trim_end()), preview);
}

#[test]
fn system_wallpaper_with_empty_configuration_uses_the_selected_appearance() {
    let folder = Path::new(
        "/System/Library/ExtensionKit/Extensions/WallpaperSequoiaExtension.appex/Contents/Resources",
    );
    if !folder.is_dir() {
        return;
    }
    let home = tempdir().unwrap();
    let store = home
        .path()
        .join("Library/Application Support/com.apple.wallpaper/Store");
    fs::create_dir_all(&store).unwrap();
    for (appearance, index) in [
        ("light", include_str!("fixtures/macos/sequoia-light.plist")),
        ("dark", include_str!("fixtures/macos/sequoia-dark.plist")),
    ] {
        fs::write(store.join("Index.plist"), index).unwrap();
        let path = success(moneta(home.path()).arg("wallpaper").output().unwrap());
        assert_eq!(
            Path::new(path.trim_end()),
            folder.join(format!("thumbnail {appearance}.heic"))
        );
    }
}

#[test]
fn live_is_an_exclusive_input_and_reaches_the_watcher() {
    let temp = tempdir().unwrap();
    for flag in ["--image", "--seed", "--scheme-file", "--preset"] {
        let output = moneta(temp.path())
            .args(["palette", "--live", flag, "2962ff"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{flag}");
    }
    let plist = success(
        moneta(temp.path())
            .args(["launch-agent", "--live", "--mode", "auto"])
            .output()
            .unwrap(),
    );
    assert!(plist.contains("<string>--live</string>"));
    assert!(plist.contains("<string>--mode=auto</string>"));
}
