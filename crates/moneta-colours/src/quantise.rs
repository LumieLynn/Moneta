//! Weighted Wu quantisation, Lab refinement and selection of the first ranked seed.
use crate::hct::{self, Hct};

mod refine;
mod samples;
use refine::refine;
pub use samples::PixelAccumulator;
pub(super) use samples::samples;

type Point = [f64; 3];

const BINS: usize = 32 * 32 * 32;

fn bin_index(r: u8, g: u8, b: u8) -> usize {
    (usize::from(r >> 3) * 32 + usize::from(g >> 3)) * 32 + usize::from(b >> 3)
}

const SIDE: usize = 33;
fn index([r, g, b]: [usize; 3]) -> usize {
    (r * SIDE + g) * SIDE + b
}

// A summed volume table makes every box query independent of the pixel count.
// Entries are population, three first moments, and the sum of squared norms.
#[derive(Clone, Copy, Default)]
struct Moments([i64; 5]);

impl Moments {
    fn plus(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + other.0[i]))
    }
    fn minus(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] - other.0[i]))
    }
    fn energy(self) -> f64 {
        let [count, r, g, b, _] = self.0.map(|x| x as f64);
        (r * r + g * g + b * b) / count
    }
}

fn integral(samples: &[(u32, u32)]) -> Vec<Moments> {
    let mut table = vec![Moments::default(); SIDE.pow(3)];
    for &(colour, count) in samples {
        let [_, r, g, b] = colour.to_be_bytes();
        let offset = index([r, g, b].map(|c| usize::from(c >> 3) + 1));
        let [r, g, b] = [r, g, b].map(i64::from);
        let delta = Moments([1, r, g, b, r * r + g * g + b * b].map(|v| v * i64::from(count)));
        table[offset] = table[offset].plus(delta);
    }
    for r in 1..SIDE {
        let mut plane = [Moments::default(); SIDE];
        for g in 1..SIDE {
            let mut line = Moments::default();
            for (b, column) in plane.iter_mut().enumerate().skip(1) {
                let i = index([r, g, b]);
                line = line.plus(table[i]);
                *column = column.plus(line);
                table[i] = table[i - SIDE * SIDE].plus(*column);
            }
        }
    }
    table
}

#[derive(Clone, Copy)]
struct Cube {
    low: [usize; 3],
    high: [usize; 3],
}

impl Cube {
    fn sum(self, table: &[Moments]) -> Moments {
        let [r0, g0, b0] = self.low;
        let [r1, g1, b1] = self.high;
        let plane = |r| {
            table[index([r, g1, b1])]
                .minus(table[index([r, g1, b0])])
                .minus(table[index([r, g0, b1])])
                .plus(table[index([r, g0, b0])])
        };
        plane(r1).minus(plane(r0))
    }

    fn variance(self, table: &[Moments]) -> f64 {
        if (0..3).all(|i| self.high[i] == self.low[i] + 1) {
            return 0.;
        }
        let total = self.sum(table);
        total.0[4] as f64 - total.energy()
    }

    fn split(self, table: &[Moments]) -> Option<(Self, Self)> {
        let total = self.sum(table);
        let mut best = 0.;
        let mut result = None;
        for axis in 0..3 {
            for cut in self.low[axis] + 1..self.high[axis] {
                let mut lower = self;
                lower.high[axis] = cut;
                let a = lower.sum(table);
                let b = total.minus(a);
                if a.0[0] == 0 || b.0[0] == 0 {
                    continue;
                }
                let score = a.energy() + b.energy();
                if score > best {
                    let mut upper = self;
                    upper.low[axis] = cut;
                    best = score;
                    result = Some((lower, upper));
                }
            }
        }
        result
    }
}

struct Clusters {
    centres: Vec<Point>,
    by_bin: Vec<u8>,
}

fn wu(samples: &[(u32, u32)]) -> Clusters {
    let table = integral(samples);
    let mut boxes = vec![(
        Cube {
            low: [0; 3],
            high: [32; 3],
        },
        f64::INFINITY,
    )];
    while boxes.len() < 128 {
        let mut next = 0;
        for i in 1..boxes.len() {
            if boxes[i].1 > boxes[next].1 {
                next = i;
            }
        }
        if boxes[next].1 <= 0. {
            break;
        }
        if let Some((a, b)) = boxes[next].0.split(&table) {
            boxes[next] = (a, a.variance(&table));
            boxes.push((b, b.variance(&table)));
        } else {
            boxes[next].1 = 0.;
        }
    }
    // The disjoint Wu boxes cover the RGB grid. Store the box containing
    // each bin so the first Lab search can start at a nearby centre.
    let mut by_bin = vec![0; BINS];
    let mut centres = Vec::with_capacity(boxes.len());
    for (label, (cube, _)) in boxes.iter().enumerate() {
        let [r0, g0, b0] = cube.low;
        let [r1, g1, b1] = cube.high;
        for r in r0..r1 {
            for g in g0..g1 {
                let offset = (r * 32 + g) * 32;
                by_bin[offset + b0..offset + b1].fill(label as u8);
            }
        }
        let [n, r, g, b, _] = cube.sum(&table).0;
        centres.push(hct::lab(u32::from_be_bytes([
            255,
            (r / n) as u8,
            (g / n) as u8,
            (b / n) as u8,
        ])));
    }
    Clusters { centres, by_bin }
}

pub fn seed(samples: &[(u32, u32)]) -> u32 {
    let colours = refine(samples, wu(samples));
    let total = colours.values().sum::<u32>() as f64;
    let mut hues = [0.; 360];
    let mut candidates = Vec::with_capacity(colours.len());
    for (colour, count) in colours {
        let hct = Hct::new(colour);
        hues[hct.hue.floor() as usize % 360] += f64::from(count);
        candidates.push((colour, hct));
    }
    let mut proportions = [0.; 360];
    for (hue, count) in hues.into_iter().enumerate() {
        for i in hue + 346..hue + 376 {
            proportions[i % 360] += count / total;
        }
    }
    let mut best = (false, -1, f64::NEG_INFINITY);
    let mut selected = 0xff4285f4;
    for (colour, hct) in candidates {
        let Some(cutoff) = (0..=20)
            .rev()
            .find(|&c| hct.chroma > f64::from(c) && hct.tone > f64::from(3 * c))
        else {
            continue;
        };
        let proportion = proportions[hct.hue.round() as usize % 360];
        let passes = hct.chroma >= 5. && proportion > 0.01;
        let weight = if hct.chroma < 48. { 0.1 } else { 0.3 };
        let score = proportion * 100. * 0.7 + (hct.chroma - 48.) * weight;
        let rank = (passes, cutoff, score);
        if rank > best {
            best = rank;
            selected = colour;
        }
    }
    selected
}
