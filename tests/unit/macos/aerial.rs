use super::resolve;
use serde_json::json;
use std::fs;

#[test]
fn the_matching_variant_wins_over_a_gallery_preview() {
    let root = tempfile::tempdir().unwrap();
    let previews = root.path().join("aerials/thumbnails");
    let manifest = root.path().join("aerials/manifest");
    fs::create_dir_all(&previews).unwrap();
    fs::create_dir_all(&manifest).unwrap();
    let group = "11111111-1111-1111-1111-111111111111";
    let gallery = previews.join(format!("{group}.png"));
    fs::write(&gallery, []).unwrap();
    let variants = [
        ("light", "landscape", "22222222-2222-2222-2222-222222222222"),
        ("dark", "landscape", "33333333-3333-3333-3333-333333333333"),
        ("light", "portrait", "44444444-4444-4444-4444-444444444444"),
        ("dark", "portrait", "55555555-5555-5555-5555-555555555555"),
    ];
    let assets = variants.map(|(appearance, orientation, id)| {
        fs::write(previews.join(format!("{id}.png")), []).unwrap();
        json!({
            "id": id,
            "subcategories": [group],
            "variant": {"appearance": appearance, "orientation": orientation}
        })
    });
    fs::write(
        manifest.join("entries.json"),
        json!({"assets": assets}).to_string(),
    )
    .unwrap();
    for (appearance, orientation, id) in variants {
        let path = resolve(
            root.path(),
            group,
            appearance == "dark",
            orientation == "portrait",
        );
        assert_eq!(path.unwrap(), previews.join(format!("{id}.png")));
    }
    fs::remove_file(manifest.join("entries.json")).unwrap();
    assert_eq!(resolve(root.path(), group, true, false).unwrap(), gallery);
}
