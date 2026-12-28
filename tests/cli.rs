mod common;

use common::{moneta, success};
use tempfile::tempdir;

#[test]
fn help_and_argument_scope() {
    let home = tempdir().unwrap();
    let help = success(
        moneta(home.path())
            .args(["watch", "--help"])
            .output()
            .unwrap(),
    );
    for text in [
        "~/.config/moneta/templates",
        "~/.local/state/moneta",
        "scheme.json",
        "sequences.txt",
        "system",
    ] {
        assert!(help.contains(text), "{help}");
    }
    for args in [
        &["palette", "--output", "ignored"][..],
        &["palette", "--image", "x", "--seed", "123456"],
        &[
            "watch",
            "--preset",
            "catppuccin/mocha/dark",
            "--mode",
            "dark",
        ],
        &["paths", "--seed", "123456"],
    ] {
        let output = moneta(home.path()).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}
