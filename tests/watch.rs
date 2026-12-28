mod common;

use common::{moneta, success};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use tempfile::tempdir;

struct Watch {
    child: Child,
    messages: Receiver<String>,
}

impl Watch {
    fn start(command: &mut Command) -> Self {
        let mut child = command
            .arg("--foreground")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, messages }
    }

    fn until(&self, expected: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut received = Vec::new();
        while let Ok(line) = self
            .messages
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            if line.contains(expected) {
                return;
            }
            received.push(line);
        }
        panic!("watch did not report {expected:?}, received {received:?}");
    }

    fn rendered(&self, path: &Path, expected: &str) {
        self.until("dynamic / ");
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(target_os = "macos")]
#[test]
fn system_mode_tracks_auto_and_temporary_overrides_without_a_wallpaper_event() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    let preferences = home.join("Library/Preferences/.GlobalPreferences.plist");
    fs::create_dir_all(preferences.parent().unwrap()).unwrap();
    let set_style = |dark: bool, automatic: bool| {
        let mut settings = String::from("<plist version=\"1.0\"><dict>");
        if automatic {
            settings.push_str("<key>AppleInterfaceStyleSwitchesAutomatically</key><true/>");
        }
        if dark {
            settings.push_str("<key>AppleInterfaceStyle</key><string>Dark</string>");
        }
        settings.push_str("</dict></plist>");
        let staging = preferences.with_extension("new");
        fs::write(&staging, settings).unwrap();
        fs::rename(staging, &preferences).unwrap();
    };
    let initial = success(moneta(home).arg("appearance").output().unwrap());
    let dark = initial.trim() == "dark";
    set_style(dark, false);
    fs::create_dir(home.join("templates")).unwrap();
    fs::write(home.join("templates/theme"), "{{ mode }}").unwrap();
    let watch = Watch::start(moneta(home).args([
        "watch",
        "--seed",
        "2962ff",
        "--mode",
        "system",
        "--templates",
        "templates",
        "--output",
        "out",
    ]));
    let theme = home.join("out/theme");
    watch.rendered(&theme, initial.trim());
    // Switch to Auto, temporarily override it, then resume the scheduled mode.
    for next in [!dark, dark, !dark] {
        set_style(next, true);
        let expected = if next { "dark" } else { "light" };
        watch.rendered(&theme, expected);
        let scheme: serde_json::Value =
            serde_json::from_slice(&fs::read(home.join("out/scheme.json")).unwrap()).unwrap();
        assert_eq!(scheme["mode"], expected);
    }
}

#[test]
fn watch_handles_replacement_and_recreated_directories() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    let root = home.join("config/moneta/templates");
    let file = root.join("theme");
    let result = home.join("state/moneta/theme");
    fs::create_dir_all(&root).unwrap();
    fs::write(&file, "first {{ mode }}").unwrap();
    let watch = Watch::start(
        moneta(home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_STATE_HOME", home.join("state"))
            .args(["watch", "--mode", "dark", "--seed", "2962ff"]),
    );
    watch.rendered(&result, "first dark");
    fs::write(home.join("replacement"), "second {{ mode }}").unwrap();
    fs::rename(home.join("replacement"), &file).unwrap();
    watch.rendered(&result, "second dark");
    fs::write(&file, "third {{ mode }}").unwrap();
    watch.rendered(&result, "third dark");
    fs::create_dir_all(home.join("new/sub")).unwrap();
    fs::write(home.join("new/sub/new"), "added {{ mode }}").unwrap();
    fs::remove_dir_all(&root).unwrap();
    fs::rename(home.join("new"), &root).unwrap();
    watch.rendered(&home.join("state/moneta/sub/new"), "added dark");
}

#[test]
fn watch_recovers_from_a_corrupt_and_replaced_image() {
    // One opaque pixel at index 0 of a two-entry GIF colour table.
    fn gif(level: u8) -> Vec<u8> {
        let mut data = b"GIF89a\x01\0\x01\0\x80\0\0".to_vec();
        data.extend([level, level, level, 0, 0, 0]);
        data.extend(b",\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0;");
        data
    }
    let temp = tempdir().unwrap();
    let home = temp.path();
    let image = home.join("wallpaper.gif");
    let output = home.join("out/theme");
    fs::create_dir(home.join("templates")).unwrap();
    fs::write(home.join("templates/theme"), "{{ mode }}").unwrap();
    fs::write(&image, gif(30)).unwrap();
    let watch = Watch::start(moneta(home).args([
        "watch",
        "--image",
        "wallpaper.gif",
        "--mode",
        "auto",
        "--templates",
        "templates",
        "--output",
        "out",
    ]));
    watch.rendered(&output, "dark");
    let previous = fs::read(home.join("out/scheme.json")).unwrap();
    fs::write(&image, b"broken").unwrap();
    watch.until("waiting for input changes");
    assert_eq!(fs::read(home.join("out/scheme.json")).unwrap(), previous);
    fs::write(home.join("new"), gif(230)).unwrap();
    fs::rename(home.join("new"), &image).unwrap();
    watch.rendered(&output, "light");
    fs::write(&image, gif(20)).unwrap();
    watch.rendered(&output, "dark");
}

#[test]
fn background_watch_starts_once_and_stops_per_output_directory() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    let run = |args: &[&str]| moneta(home).args(args).output().unwrap();
    let start = [
        "watch",
        "--seed",
        "2962ff",
        "--mode",
        "light",
        "--output",
        "preview",
        "--templates",
        "my templates",
        "--icon-theme",
        "Custom & Light",
    ];
    let status = ["watch", "status", "--output", "preview"];
    let stop = ["watch", "stop", "--output", "preview"];
    fs::create_dir(home.join("my templates")).unwrap();
    fs::write(
        home.join("my templates/theme"),
        "{{ mode }} {{ iconTheme }}",
    )
    .unwrap();
    assert!(success(run(&status)).starts_with("stopped"));
    assert!(!home.join("preview").exists());
    let message = success(run(&start));
    let marker = home.join("preview/.watch/pid");
    let pid = fs::read_to_string(&marker).unwrap();
    let pid = pid.trim();
    assert!(message.contains(pid));
    assert_eq!(
        fs::read_to_string(home.join("preview/theme")).unwrap(),
        "light Custom & Light"
    );
    assert!(home.join("preview/.watch/watch.log").is_file());
    assert!(success(run(&status)).contains(&format!("running (pid {pid})")));
    assert!(success(run(&["watch", "status"])).starts_with("stopped"));
    let duplicate = run(&start);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already running"));
    success(run(&stop));
    assert!(!marker.exists());
    assert!(success(run(&status)).starts_with("stopped"));
    // A dead process may leave a marker, but its kernel lock has been released.
    fs::write(&marker, std::process::id().to_string()).unwrap();
    assert!(success(run(&status)).starts_with("stopped"));
    success(run(&start));
    success(run(&stop));
}

#[test]
fn background_start_reports_render_errors_and_releases_the_lock() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    let result = moneta(home)
        .args(["watch", "--image", "missing.png"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("missing.png"));
    assert!(!home.join(".local/state/moneta/.watch/pid").exists());
    let status = success(moneta(home).args(["watch", "status"]).output().unwrap());
    assert!(status.starts_with("stopped"));
}
