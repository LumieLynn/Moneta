#[cfg(target_os = "macos")]
mod imageio;
#[cfg(not(target_os = "macos"))]
mod raster;
mod scanlines;

#[cfg(target_os = "macos")]
use imageio as platform;
use moneta_colours::Analysis;
#[cfg(not(target_os = "macos"))]
use raster as platform;
use std::path::Path;

const TARGET_PIXELS: usize = (1 << 20) + 1;
const MAX_FRAMES: usize = 300;

pub fn analyse(path: &Path, frame: usize) -> Result<Analysis, String> {
    // Release the decoder and its scratch space before clustering the colours.
    match scanlines::decode(path, frame) {
        Ok(Some(pixels)) => pixels.finish(),
        Ok(None) => platform::decode(path, frame),
        Err(error) => Err(error.to_string()),
    }
    .map_err(|error| format!("{}: {error}", path.display()))
}

fn sample_size(width: usize, height: usize, target: usize) -> (usize, usize) {
    if width * height <= target {
        return (width, height);
    }
    let factor = (target as f64 / (width * height) as f64).sqrt();
    (
        (width as f64 * factor).ceil() as usize,
        (height as f64 * factor).ceil() as usize,
    )
}

fn analyse_frames<'a>(
    width: usize,
    height: usize,
    mut frames: impl ExactSizeIterator<Item = &'a [[u8; 4]]>,
) -> Result<Analysis, String> {
    let count = frames.len();
    if count == 0 || width == 0 || height == 0 {
        return Err("empty image".into());
    }
    if count == 1 {
        return Analysis::analyse_rgba(frames.next().unwrap());
    }

    // Use identical area sampling on every platform, including partial edge cells.
    let (dw, dh) = sample_size(width, height, TARGET_PIXELS.div_ceil(count));
    let mut pixels = Vec::with_capacity(dw * dh * count);
    for frame in frames {
        if frame.len() != width * height {
            return Err("inconsistent animation dimensions".into());
        }
        if (dw, dh) == (width, height) {
            pixels.extend_from_slice(frame);
            continue;
        }
        for y in 0..dh {
            let (top, bottom) = (y * height / dh, (y + 1) * height / dh);
            for x in 0..dw {
                let (left, right) = (x * width / dw, (x + 1) * width / dw);
                let mut sums = [0usize; 4];
                for row in top..bottom {
                    let offset = row * width;
                    for pixel in &frame[offset + left..offset + right] {
                        for (sum, byte) in sums.iter_mut().zip(pixel) {
                            *sum += usize::from(*byte);
                        }
                    }
                }
                let area = (right - left) * (bottom - top);
                pixels.push(sums.map(|sum| (sum / area) as u8));
            }
        }
    }
    Analysis::analyse_rgba(&pixels)
}

#[cfg(test)]
#[path = "../../tests/unit/media.rs"]
mod tests;
