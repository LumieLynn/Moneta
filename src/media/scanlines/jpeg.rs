use super::{DecodeResult, MAX_SIDE, collect, rgb};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
};
use zune_jpeg::{
    JpegDecoder, ScanlineReadStatus, ScanlineStatus,
    errors::DecodeErrors,
    zune_core::{colorspace::ColorSpace, options::DecoderOptions},
};

pub(super) fn decode(input: BufReader<File>) -> DecodeResult {
    let input = JpegInput {
        reader: input,
        position: 0,
    };
    let options = DecoderOptions::default()
        .set_max_width(MAX_SIDE)
        .set_max_height(MAX_SIDE)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(input, options);
    match decoder.decode_headers() {
        Err(DecodeErrors::Unsupported(_)) => return Ok(None),
        result => result?,
    }
    let (width, height) = decoder.dimensions().ok_or("missing JPEG dimensions")?;
    // JPEGs with a delayed height declaration cannot be read in scanline mode.
    if height == 0 || decoder.output_colorspace() != Some(ColorSpace::RGB) {
        return Ok(None);
    }
    let mut scan = decoder.scanline_output();
    let stride = width * 3;
    let pixels = collect(
        width,
        height,
        stride,
        |buffer| match scan.read_scanlines(buffer, stride)? {
            ScanlineReadStatus::RowsProcessed { rows } if rows > 0 => Ok(rows * stride),
            ScanlineReadStatus::Complete => Ok(0),
            _ => Err("incomplete JPEG scan".into()),
        },
        |pixels, data| pixels.push(rgb(data)),
    )?;
    if scan.finish()? != ScanlineStatus::Complete {
        return Err("incomplete JPEG stream".into());
    }
    Ok(Some(pixels))
}

// JPEG entropy decoding repeatedly rewinds a few bytes. BufReader::seek
// discards the buffer even for those small moves. Keep the logical offset
// here so relative seeks and position queries stay in memory.
struct JpegInput {
    reader: BufReader<File>,
    position: u64,
}

impl Read for JpegInput {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.reader.read(buffer)?;
        self.position += read as u64;
        Ok(read)
    }
}

impl BufRead for JpegInput {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.reader.fill_buf()
    }

    fn consume(&mut self, amount: usize) {
        self.reader.consume(amount);
        self.position += amount as u64;
    }
}

impl Seek for JpegInput {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        if let SeekFrom::Current(offset) = from {
            let position = self
                .position
                .checked_add_signed(offset)
                .ok_or(io::ErrorKind::InvalidInput)?;
            self.reader.seek_relative(offset)?;
            self.position = position;
        } else {
            self.position = self.reader.seek(from)?;
        }
        Ok(self.position)
    }
}
