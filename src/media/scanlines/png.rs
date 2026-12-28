use super::{DecodeResult, collect, rgb};
use png::{BitDepth, ColorType, Decoder, Transformations};
use std::{fs::File, io::BufReader};

pub(super) fn decode(input: BufReader<File>) -> DecodeResult {
    let mut decoder = Decoder::new(input);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let info = reader.info();
    // Adam7 pass order differs from the pixel order used by exact sampling.
    if info.interlaced || info.animation_control.is_some() {
        return Ok(None);
    }
    let (width, height) = info.size();
    let (colour, depth) = reader.output_color_type();
    let stride = reader
        .output_line_size(width)
        .ok_or("invalid PNG row size")?;
    let mut converted = Vec::new();
    let pixels = collect(
        width as usize,
        height as usize,
        stride,
        |buffer| {
            let mut used = 0;
            for row in buffer.chunks_exact_mut(stride) {
                if reader.read_row(row)?.is_none() {
                    break;
                }
                used += stride;
            }
            Ok(used)
        },
        |pixels, bytes| {
            let data = if depth == BitDepth::Sixteen {
                // Match image's rounded 16-to-8 bit conversion on Linux.
                converted.clear();
                let (samples, _) = bytes.as_chunks::<2>();
                converted.extend(samples.iter().map(|&pair| {
                    let value = u32::from(u16::from_be_bytes(pair));
                    ((value + 128) / 257) as u8
                }));
                converted.as_slice()
            } else {
                bytes
            };
            match colour {
                ColorType::Rgba => pixels.push(data.as_chunks::<4>().0.iter().copied()),
                ColorType::Rgb => pixels.push(rgb(data)),
                ColorType::Grayscale => pixels.push(data.iter().map(|&v| [v, v, v, 255])),
                ColorType::GrayscaleAlpha => {
                    pixels.push(data.as_chunks::<2>().0.iter().map(|&[v, a]| [v, v, v, a]))
                }
                ColorType::Indexed => Err("unexpanded PNG palette".into()),
            }
        },
    )?;
    reader.finish()?;
    Ok(Some(pixels))
}
