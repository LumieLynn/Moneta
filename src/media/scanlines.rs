//! Stream ordinary still images into the colour engine on both platforms.
mod jpeg;
mod png;

use moneta_colours::PixelAccumulator;
use std::{
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
    sync::mpsc::sync_channel,
    thread,
};

const MAX_SIDE: usize = 32768;
const MAX_PIXELS: usize = 1 << 28;
const BATCH_BYTES: usize = 256 << 10;
const PARALLEL_THRESHOLD: usize = 1 << 18;
type DecodeResult = Result<Option<PixelAccumulator>, Box<dyn Error>>;

// None delegates formats that require frame selection or compositing to the
// platform decoder. Detect by signature, including extensionless wallpapers.
pub(super) fn decode(path: &Path, frame: usize) -> DecodeResult {
    if frame != 0 {
        return Ok(None);
    }
    let mut input = BufReader::with_capacity(128 << 10, File::open(path)?);
    let header = input.fill_buf()?;
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        return png::decode(input);
    }
    if header.starts_with(&[0xff, 0xd8, 0xff]) {
        return jpeg::decode(input);
    }
    Ok(None)
}

// Decode and count full-resolution rows concurrently on larger images. Two
// reusable buffers bound memory even when decoding gets ahead of counting.
fn collect(
    width: usize,
    height: usize,
    stride: usize,
    mut read: impl FnMut(&mut [u8]) -> Result<usize, Box<dyn Error>>,
    mut count: impl FnMut(&mut PixelAccumulator, &[u8]) -> Result<(), String> + Send,
) -> Result<PixelAccumulator, Box<dyn Error>> {
    if width > MAX_SIDE || height > MAX_SIDE || width * height > MAX_PIXELS {
        return Err("image too large".into());
    }
    let mut pixels = PixelAccumulator::new(width * height)?;
    let rows = (BATCH_BYTES / stride).clamp(1, 32).min(height);
    let batch = rows * stride;
    let parallel = width * height > PARALLEL_THRESHOLD
        && thread::available_parallelism().is_ok_and(|n| n.get() > 1);
    if !parallel {
        let mut buffer = vec![0; batch];
        loop {
            let used = read(&mut buffer)?;
            if used == 0 {
                return Ok(pixels);
            }
            count(&mut pixels, &buffer[..used])?;
        }
    }

    thread::scope(|scope| {
        let (send, filled) = sync_channel::<(Vec<u8>, usize)>(2);
        let (recycle, free) = sync_channel(2);
        for _ in 0..2 {
            recycle.send(vec![0; batch])?;
        }
        let worker = thread::Builder::new().spawn_scoped(scope, move || {
            for (buffer, used) in filled {
                count(&mut pixels, &buffer[..used])?;
                if recycle.send(buffer).is_err() {
                    break;
                }
            }
            Ok::<_, String>(pixels)
        })?;
        while let Ok(mut buffer) = free.recv() {
            let used = read(&mut buffer)?;
            if used == 0 || send.send((buffer, used)).is_err() {
                break;
            }
        }
        drop(send);
        worker
            .join()
            .map_err(|_| "colour analysis worker failed")?
            .map_err(Into::into)
    })
}

fn rgb(bytes: &[u8]) -> impl ExactSizeIterator<Item = [u8; 4]> {
    let (pixels, _) = bytes.as_chunks::<3>();
    pixels.iter().map(|&[r, g, b]| [r, g, b, 255])
}
