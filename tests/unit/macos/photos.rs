use super::{current, visible};
use crate::desktop::Inputs;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

#[test]
fn separates_the_displayed_photo_from_its_prefetch() {
    let read = |ms, name: &str| (UNIX_EPOCH + Duration::from_millis(ms), PathBuf::from(name));
    let reads = vec![
        read(5_130, "next"),
        read(1, "older"),
        read(5_000, "displayed"),
    ];
    assert_eq!(visible(reads).unwrap(), Path::new("displayed"));
    assert_eq!(
        visible(vec![read(0, "older"), read(5_000, "only")]).unwrap(),
        Path::new("only")
    );
    assert!(visible(vec![read(0, "a"), read(0, "b")]).is_none());
}

#[test]
fn tracks_the_catalog_and_original_but_decodes_the_derivative() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("Test.photoslibrary");
    let original = library.join("originals/1/11111111-1111-1111-1111-111111111111.jpeg");
    let preview = library.join("resources/derivatives/1/thumbnail.jpeg");
    for file in [&original, &preview] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, []).unwrap();
    }
    let model = temp.path().join("image-desktop");
    let catalog = include_str!("../../fixtures/macos/photo-catalog.plist")
        .replace("__PREVIEW__", preview.to_str().unwrap());
    fs::write(&model, catalog).unwrap();

    let mut inputs = Inputs::default();
    assert_eq!(current(&mut inputs, &model).unwrap(), preview);
    assert!(inputs.paths().contains(&model));
    assert!(inputs.paths().contains(&original));
    fs::remove_file(&original).unwrap();
    assert!(current(&mut inputs, &model).is_err());
}
