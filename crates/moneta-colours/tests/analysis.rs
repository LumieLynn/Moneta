use moneta_colours::{Analysis, PixelAccumulator};

#[test]
fn ignores_transparency_and_preserves_a_single_colour() {
    let analysis = Analysis::analyse_rgba(&[[255, 1, 1, 0], [41, 98, 255, 255]]).unwrap();
    assert_eq!(analysis.seed, 0xff2962ff);
    assert!(Analysis::analyse_rgba(&[[12, 34, 56, 0]]).is_err());
}

#[test]
fn large_image_rounds_each_bin_after_combining_all_chunks() {
    // Only four pixels are opaque. They share one bin across the first and
    // last chunks, with a fractional green mean of 97.75.
    let mut pixels = vec![[255, 0, 0, 254]; (1 << 20) + 5];
    pixels[..3].fill([40, 96, 255, 255]);
    *pixels.last_mut().unwrap() = [44, 103, 255, 255];
    assert_eq!(Analysis::analyse_rgba(&pixels).unwrap().seed, 0xff2962ff);
}

#[test]
fn lab_search_preserves_the_reference_seed_across_wu_boxes() {
    let pixels: Vec<_> = (0..=255)
        .flat_map(|r| (0..=255).map(move |g| [r, g, 255 - r, 255]))
        .collect();
    // Reference from m3colours f38b918 with the Linux assignment sequence.
    assert_eq!(Analysis::analyse_rgba(&pixels).unwrap().seed, 0xffe8f018);
}

#[test]
fn streaming_respects_the_whole_image_threshold_and_opaque_pixel_order() {
    let colours = [
        [44, 103, 255, 255],
        [255, 0, 0, 254],
        [40, 96, 255, 255],
        [40, 96, 255, 255],
        [40, 96, 255, 255],
    ];
    let pixels: Vec<_> = colours.into_iter().cycle().take((1 << 20) + 1).collect();
    for len in [1 << 20, (1 << 20) + 1] {
        let expected = Analysis::analyse_rgba(&pixels[..len]).unwrap();
        let mut stream = PixelAccumulator::new(len).unwrap();
        for chunk in pixels[..len].chunks(113) {
            stream.push(chunk.iter().copied()).unwrap();
        }
        let actual = stream.finish().unwrap();
        assert_eq!(actual.seed, expected.seed);
        assert_eq!(actual.mode(), expected.mode());
        assert_eq!(actual.flavour(), expected.flavour());
    }
}

#[test]
fn streaming_rejects_missing_or_extra_pixels() {
    assert!(PixelAccumulator::new(0).is_err());
    let mut stream = PixelAccumulator::new(2).unwrap();
    stream.push([[0, 0, 0, 255]].into_iter()).unwrap();
    assert!(stream.push([[1, 2, 3, 255]; 2].into_iter()).is_err());
    assert!(stream.finish().is_err());
}
