use super::{analyse, scanlines};
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};
use moneta_colours::Analysis;
use png::{BitDepth, ColorType, Encoder};
use std::{fs, path::Path};
use tempfile::tempdir;

// Use the previous Linux full-frame decoder as a reference
// for row order, channel expansion, conversion and the last partial stripe.
fn compare_with_full_frame(path: &Path, encoded: &[u8]) {
    fs::write(path, encoded).unwrap();
    let rgba = image::load_from_memory(encoded).unwrap().into_rgba8();
    let reference = Analysis::analyse_rgba(rgba.as_raw().as_chunks::<4>().0).unwrap();
    let pixels = scanlines::decode(path, 0).unwrap().unwrap();
    let streamed = pixels.finish().unwrap();
    assert_eq!(streamed.seed, reference.seed);
    assert_eq!(streamed.mode(), reference.mode());
    assert_eq!(streamed.flavour(), reference.flavour());
}

#[test]
fn jpeg_crosses_file_buffers_and_ends_with_a_partial_stripe() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("extensionless");
    let (width, height) = (1281, 821);
    let mut state = 1u32;
    let rgb: Vec<_> = (0..width * height * 3)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        })
        .collect();
    let mut encoded = Vec::new();
    JpegEncoder::new(&mut encoded)
        .encode(&rgb, width, height, ExtendedColorType::Rgb8)
        .unwrap();
    assert!(encoded.len() > 128 << 10);
    compare_with_full_frame(&path, &encoded);

    fs::write(&path, &encoded[..encoded.len() / 2]).unwrap();
    assert!(analyse(&path, 0).is_err());
}

#[test]
fn png_expands_palette_and_grayscale_and_rounds_sixteen_bit_samples() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("wallpaper.jpg");
    for (colour, depth, bytes) in [
        (ColorType::Indexed, BitDepth::One, &[0b0100_0000][..]),
        (ColorType::Grayscale, BitDepth::Two, &[0b1011_0000]),
        (
            ColorType::GrayscaleAlpha,
            BitDepth::Eight,
            &[3, 255, 200, 64],
        ),
        (ColorType::Rgb, BitDepth::Eight, &[1, 2, 3, 4, 5, 6]),
        (
            ColorType::Rgba,
            BitDepth::Sixteen,
            &[40, 255, 98, 98, 255, 255, 255, 255, 1, 0, 2, 0, 3, 0, 4, 0],
        ),
    ] {
        let mut encoded = Vec::new();
        let mut encoder = Encoder::new(&mut encoded, 2, 1);
        encoder.set_color(colour);
        encoder.set_depth(depth);
        if colour == ColorType::Indexed {
            encoder.set_palette([255, 0, 0, 41, 98, 255].as_slice());
            encoder.set_trns([128, 255].as_slice());
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(bytes).unwrap();
        writer.finish().unwrap();
        compare_with_full_frame(&path, &encoded);

        fs::write(&path, &encoded[..encoded.len() - 8]).unwrap();
        assert!(analyse(&path, 0).is_err());
    }
}

#[test]
fn large_rgba_png_counts_opaque_pixels_across_buffer_boundaries() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("wallpaper");
    let (width, height) = (1371, 811);
    let mut rgba = vec![0; width * height * 4];
    let visible = [41, 98, 255, 255];
    rgba[..4].copy_from_slice(&visible);
    rgba[(width * height - 1) * 4..].copy_from_slice(&[43, 100, 255, 255]);
    let mut encoded = Vec::new();
    let mut encoder = Encoder::new(&mut encoded, width as u32, height as u32);
    encoder.set_color(ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&rgba).unwrap();
    writer.finish().unwrap();
    compare_with_full_frame(&path, &encoded);
    assert_eq!(analyse(&path, 0).unwrap().seed, 0xff2a63ff);
}

#[test]
fn animations_and_explicit_frame_indices_use_the_platform_decoder() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("animation.png");
    let mut encoder = Encoder::new(fs::File::create(&path).unwrap(), 1, 1);
    encoder.set_color(ColorType::Rgba);
    encoder.set_animated(2, 0).unwrap();
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[10, 20, 30, 255]).unwrap();
    writer.write_image_data(&[200, 210, 220, 255]).unwrap();
    writer.finish().unwrap();
    assert!(scanlines::decode(&path, 0).unwrap().is_none());
    assert!(scanlines::decode(&path, 1).unwrap().is_none());
    assert!(analyse(&path, 0).is_ok());
}
