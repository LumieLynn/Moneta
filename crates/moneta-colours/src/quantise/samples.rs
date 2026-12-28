//! Collect weighted colours from an image or a stream of decoded rows.
use super::{BINS, bin_index};
use crate::Analysis;
use std::{collections::HashMap, thread};

const EXACT_LIMIT: usize = 1 << 20;
type Samples = Vec<(u32, u32)>;

/// Collect RGBA pixels in image order without retaining a decoded frame.
/// The total pixel count determines the same quantisation strategy as
/// [`Analysis::analyse_rgba`], regardless of the size of each batch.
pub struct PixelAccumulator {
    remaining: usize,
    storage: Storage,
}

enum Storage {
    Exact(Exact),
    Binned(Histogram),
}

impl PixelAccumulator {
    pub fn new(pixel_count: usize) -> Result<Self, String> {
        // Each bin sums three-bit channel remainders, then adds half the
        // count for rounding. Keep those sums within u32 even for flat images.
        if pixel_count == 0 || pixel_count > u32::MAX as usize / 8 {
            return Err("invalid image size".into());
        }
        let storage = if pixel_count <= EXACT_LIMIT {
            Storage::Exact(Exact::new(pixel_count))
        } else {
            Storage::Binned(Histogram::new())
        };
        Ok(Self {
            remaining: pixel_count,
            storage,
        })
    }

    /// Supply a batch of RGBA pixels, including any transparent pixels.
    pub fn push(&mut self, pixels: impl ExactSizeIterator<Item = [u8; 4]>) -> Result<(), String> {
        self.remaining = self
            .remaining
            .checked_sub(pixels.len())
            .ok_or("too many image pixels")?;
        match &mut self.storage {
            Storage::Exact(exact) => exact.extend(pixels),
            Storage::Binned(histogram) => histogram.extend(pixels),
        }
        Ok(())
    }

    pub fn finish(self) -> Result<Analysis, String> {
        if self.remaining != 0 {
            return Err("incomplete image".into());
        }
        let samples = match self.storage {
            Storage::Exact(exact) => exact.samples,
            Storage::Binned(histogram) => from_bins(histogram.collapse()),
        };
        Analysis::from_samples(&samples)
    }
}

// Preserve first occurrence order for reproducible initial cluster assignments.
struct Exact {
    offsets: HashMap<u32, u32>,
    samples: Samples,
}

impl Exact {
    fn new(pixel_count: usize) -> Self {
        let capacity = pixel_count.min(1 << 16);
        Self {
            offsets: HashMap::with_capacity(capacity),
            samples: Samples::with_capacity(capacity),
        }
    }

    fn extend(&mut self, pixels: impl Iterator<Item = [u8; 4]>) {
        for [r, g, b, alpha] in pixels {
            if alpha != 255 {
                continue;
            }
            let colour = u32::from_be_bytes([alpha, r, g, b]);
            let index = *self.offsets.entry(colour).or_insert_with(|| {
                self.samples.push((colour, 0));
                (self.samples.len() - 1) as u32
            });
            self.samples[index as usize].1 += 1;
        }
    }
}

// Adjacent pixels often hit the same bin. Four independent counters let
// the CPU overlap updates even in long runs of nearly identical colours.
struct Histogram {
    bins: Vec<[[u32; 4]; 4]>,
}

impl Histogram {
    fn new() -> Self {
        Self {
            bins: vec![[[0; 4]; 4]; BINS],
        }
    }

    fn extend(&mut self, pixels: impl Iterator<Item = [u8; 4]>) {
        for (i, [r, g, b, a]) in pixels.enumerate() {
            if a != 255 {
                continue;
            }
            // The bin index already encodes the high five bits of each channel.
            let bin = &mut self.bins[bin_index(r, g, b)][i % 4];
            bin[0] += 1;
            bin[1] += u32::from(r & 7);
            bin[2] += u32::from(g & 7);
            bin[3] += u32::from(b & 7);
        }
    }

    fn collapse(self) -> Vec<[u32; 4]> {
        self.bins
            .into_iter()
            .map(|[a, b, c, d]| std::array::from_fn(|i| a[i] + b[i] + c[i] + d[i]))
            .collect()
    }
}

fn histogram(pixels: &[[u8; 4]]) -> Vec<[u32; 4]> {
    let mut histogram = Histogram::new();
    histogram.extend(pixels.iter().copied());
    histogram.collapse()
}

pub(crate) fn samples(pixels: &[[u8; 4]]) -> Samples {
    if pixels.len() <= EXACT_LIMIT {
        let mut exact = Exact::new(pixels.len());
        exact.extend(pixels.iter().copied());
        return exact.samples;
    }
    // Limit scratch space to four 2 MiB histograms, including the caller's.
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4)
        .min(pixels.len().div_ceil(1 << 19));
    let bins = thread::scope(|scope| {
        let mut chunks = pixels.chunks(pixels.len().div_ceil(workers));
        let first = chunks.next().unwrap();
        let jobs: Vec<_> = chunks
            .map(|chunk| {
                let job = thread::Builder::new().spawn_scoped(scope, move || histogram(chunk));
                (chunk, job)
            })
            .collect();
        let mut bins = histogram(first);
        for (chunk, job) in jobs {
            let partial = match job {
                Ok(worker) => worker.join().unwrap(),
                Err(_) => histogram(chunk),
            };
            // Round only once, after merging all counts and channel sums.
            for (bin, part) in bins.iter_mut().zip(partial) {
                for i in 0..4 {
                    bin[i] += part[i];
                }
            }
        }
        bins
    });
    from_bins(bins)
}

fn from_bins(bins: Vec<[u32; 4]>) -> Samples {
    bins.into_iter()
        .enumerate()
        .filter_map(|(i, [count, r, g, b])| {
            if count == 0 {
                return None;
            }
            let channel = |shift: usize, sum: u32| {
                (((i >> shift) & 31) << 3) as u8 | ((sum + count / 2) / count) as u8
            };
            Some((
                u32::from_be_bytes([255, channel(10, r), channel(5, g), channel(0, b)]),
                count,
            ))
        })
        .collect()
}
