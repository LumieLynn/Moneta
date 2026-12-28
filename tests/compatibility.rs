mod common;

use common::{moneta, success};
use serde_json::Value;
use tempfile::tempdir;

#[test]
fn matches_upstream_content_dark_hard() {
    let home = tempdir().unwrap();
    let output = success(
        moneta(home.path())
            .args([
                "palette",
                "--seed",
                "2962ff",
                "--flavour",
                "content",
                "--mode",
                "dark",
                "--style",
                "dynamic-hard",
            ])
            .output()
            .unwrap(),
    );
    let mut scheme: Value = serde_json::from_str(&output).unwrap();
    let colours = scheme["colours"].as_object_mut().unwrap();
    // Check the extra role separately so the original 95-role fixture stays exact.
    assert_eq!(colours.remove("shadow"), Some(Value::from("000000")));
    let expected: serde_json::Map<_, _> = include_str!("fixtures/content-dark.txt")
        .lines()
        .map(|line| {
            let (role, colour) = line.split_once(' ').unwrap();
            (role.to_owned(), Value::from(colour))
        })
        .collect();
    assert_eq!(expected.len(), 95);
    assert_eq!(colours, &expected);
}
