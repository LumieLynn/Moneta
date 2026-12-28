mod common;

use common::{moneta, success};
use std::fs;
use tempfile::tempdir;

#[test]
fn defaults_render_nested_templates_and_ignore_unrelated_cwd() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    let templates = home.join(".config/moneta/templates");
    let state = home.join(".local/state/moneta");
    let cwd = home.join("other");
    fs::create_dir_all(templates.join("web")).unwrap();
    fs::create_dir(&cwd).unwrap();
    fs::write(cwd.join("templates.json"), "invalid").unwrap();
    fs::write(cwd.join("kitty.conf"), "unrelated").unwrap();
    fs::write(
        templates.join("web/theme.css"),
        "#{{ primary.hex }} #{{ shadow.hex }}80",
    )
    .unwrap();
    fs::write(
        templates.join("theme.ini"),
        "{{ mode ? light=day | night }} {{ unknown.hex }}",
    )
    .unwrap();
    let paths = success(
        moneta(home)
            .current_dir(&cwd)
            .arg("paths")
            .output()
            .unwrap(),
    );
    assert!(paths.contains(state.join("web/theme.css").to_str().unwrap()));
    assert!(!state.exists());
    success(
        moneta(home)
            .current_dir(&cwd)
            .args(["apply", "--seed", "2962ff", "--mode", "light"])
            .output()
            .unwrap(),
    );
    let scheme: serde_json::Value =
        serde_json::from_slice(&fs::read(state.join("scheme.json")).unwrap()).unwrap();
    assert_eq!(scheme["colours"].as_object().unwrap().len(), 96);
    assert_eq!(scheme["colours"]["shadow"], "000000");
    let primary = scheme["colours"]["primary"].as_str().unwrap();
    assert_eq!(
        fs::read_to_string(state.join("web/theme.css")).unwrap(),
        format!("#{primary} #00000080")
    );
    assert_eq!(
        fs::read_to_string(state.join("theme.ini")).unwrap(),
        "day {{ unknown.hex }}"
    );
    assert!(!state.join("kitty.conf").exists());
    assert_eq!(
        fs::read_to_string(state.join("sequences.txt"))
            .unwrap()
            .matches("\x1b]")
            .count(),
        23
    );
}

#[test]
fn a_bad_last_destination_preserves_the_previous_generation() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    fs::create_dir(home.join("tpl")).unwrap();
    fs::write(home.join("tpl/theme"), "{{ mode }}").unwrap();
    fs::create_dir_all(home.join("out/theme")).unwrap();
    fs::write(home.join("out/scheme.json"), "original").unwrap();
    let result = moneta(home)
        .args([
            "apply",
            "--seed",
            "123456",
            "--templates",
            "tpl",
            "--output",
            "out",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(
        fs::read_to_string(home.join("out/scheme.json")).unwrap(),
        "original"
    );
    assert!(!home.join("out/sequences.txt").exists());
}

#[test]
fn maps_from_the_config_and_to_home_with_xdg_state() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    fs::create_dir(home.join("maps")).unwrap();
    fs::write(home.join("maps/a"), "{{ mode }}").unwrap();
    fs::write(
        home.join("maps/templates.json"),
        r#"[{"from":"a","to":"custom/b"}]"#,
    )
    .unwrap();
    success(
        moneta(home)
            .env("XDG_STATE_HOME", home.join("state"))
            .args([
                "apply",
                "--templates",
                "maps/templates.json",
                "--preset",
                "catppuccin/mocha/dark",
            ])
            .output()
            .unwrap(),
    );
    assert_eq!(fs::read_to_string(home.join("custom/b")).unwrap(), "dark");
    assert!(home.join("state/moneta/scheme.json").is_file());
}
