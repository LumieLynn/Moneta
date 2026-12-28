use super::{MAX_FRAMES, analyse_frames};
use image::{
    AnimationDecoder, DynamicImage, Frames, ImageFormat, ImageReader,
    codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder},
};
use moneta_colours::Analysis;
use std::path::Path;

fn animation(frames: Frames<'_>) -> Result<Analysis, String> {
    let mut decoded = Vec::new();
    let mut bytes = 0usize;
    for frame in frames.take(MAX_FRAMES) {
        let buffer = frame.map_err(|e| e.to_string())?.into_buffer();
        bytes += buffer.len();
        if bytes > 1 << 30 {
            return Err("animated image too large".into());
        }
        decoded.push(buffer);
    }
    let first = decoded.first().ok_or("empty image")?;
    analyse_frames(
        first.width() as usize,
        first.height() as usize,
        decoded
            .iter()
            .map(|frame| frame.as_raw().as_chunks::<4>().0),
    )
}

pub(super) fn decode(path: &Path, _frame: usize) -> Result<Analysis, String> {
    let reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?;
    let decoded = match reader.format() {
        Some(ImageFormat::Gif) => {
            let decoder = GifDecoder::new(reader.into_inner()).map_err(|e| e.to_string())?;
            return animation(decoder.into_frames());
        }
        Some(ImageFormat::Png) => {
            let decoder = PngDecoder::new(reader.into_inner()).map_err(|e| e.to_string())?;
            if decoder.is_apng().map_err(|e| e.to_string())? {
                let apng = decoder.apng().map_err(|e| e.to_string())?;
                return animation(apng.into_frames());
            }
            DynamicImage::from_decoder(decoder)
        }
        Some(ImageFormat::WebP) => {
            let decoder = WebPDecoder::new(reader.into_inner()).map_err(|e| e.to_string())?;
            if decoder.has_animation() {
                return animation(decoder.into_frames());
            }
            DynamicImage::from_decoder(decoder)
        }
        _ => reader.decode(),
    };
    let pixels = decoded.map_err(|e| e.to_string())?.into_rgba8();
    Analysis::analyse_rgba(pixels.as_raw().as_chunks::<4>().0)
}
