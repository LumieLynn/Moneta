unsafe extern "C" {
    fn moneta_convert_frame(
        source: *const u8,
        stride: usize,
        width: usize,
        height: usize,
        previous: *const u8,
        output: *mut u8,
    ) -> bool;
}

#[test]
fn live_frames_ignore_padding_empty_frames_and_small_changes() {
    // Two one-pixel BGRA rows with four bytes of padding per row.
    let mut bgra = [30, 20, 10, 255, 99, 99, 99, 99, 60, 50, 40, 255, 0, 0, 0, 0];
    let mut rgba = [0; 8];
    let mut convert = |bytes: &[u8; 16], previous| unsafe {
        moneta_convert_frame(bytes.as_ptr(), 8, 1, 2, previous, rgba.as_mut_ptr())
    };
    assert!(!convert(&[0; 16], std::ptr::null()));
    assert!(convert(&bgra, std::ptr::null()));
    let accepted = [10u8, 20, 30, 255, 40, 50, 60, 255];
    assert!(!convert(&bgra, accepted.as_ptr()));
    bgra[0] += 1;
    assert!(!convert(&bgra, accepted.as_ptr()));
    bgra[0] += 80;
    assert!(convert(&bgra, accepted.as_ptr()));
    assert_eq!(rgba, [10, 20, 111, 255, 40, 50, 60, 255]);
}
