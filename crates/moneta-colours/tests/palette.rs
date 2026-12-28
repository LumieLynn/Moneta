use moneta_colours::{Mode, Palette, presets};

#[test]
fn presets_have_all_roles() {
    assert_eq!(presets().count(), 29);
    for (id, _) in presets() {
        let palette = Palette::preset(id).unwrap();
        assert_eq!(palette.colours.len(), 96, "{id}");
        assert_eq!(palette.colours["shadow"], 0xff00_0000, "{id}");
    }
}

#[test]
fn custom_schemes_can_override_the_default_shadow() {
    let (_, source) = presets().next().unwrap();
    let custom = format!("{source}\nshadow 123456");
    let palette = Palette::from_text("user", "custom", Mode::Light, &custom).unwrap();
    assert_eq!(palette.colours["shadow"], 0xff12_3456);
}
