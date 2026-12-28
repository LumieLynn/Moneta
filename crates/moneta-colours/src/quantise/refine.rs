//! Weighted Lab refinement with triangle bounds for the nearest-centre search.
use super::{Clusters, Point, bin_index};
use crate::hct;
use std::collections::BTreeMap;

const MIN_IMPROVEMENT: f64 = 3.0;

// Match glibc's seeded additive sequence on every OS, without global RNG state.
fn assignments(count: usize, clusters: usize) -> Vec<usize> {
    let mut state = [42688u32; 31];
    for i in 1..31 {
        state[i] = (16807 * u64::from(state[i - 1]) % 0x7fff_ffff) as u32;
    }
    (0..count + 310)
        .map(|i| {
            let head = (i + 3) % 31;
            state[head] = state[head].wrapping_add(state[i % 31]);
            (state[head] >> 1) as usize % clusters
        })
        .skip(310)
        .collect()
}

fn distance_squared(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn nearest(
    point: Point,
    anchor: usize,
    centres: &[Point],
    neighbours: &[(f64, usize)],
) -> (usize, f64) {
    let radius = distance_squared(point, centres[anchor]);
    let mut best = radius;
    let mut label = anchor;
    for &(separation, j) in neighbours {
        // A better centre must be within sqrt(radius) + sqrt(best) of
        // the anchor. Its squared distance is at most 2 * (radius + best).
        if separation > 2. * (radius + best) {
            break;
        }
        let candidate = distance_squared(point, centres[j]);
        if candidate < best || (candidate == best && j < label) {
            best = candidate;
            label = j;
        }
    }
    (label, best.sqrt())
}

pub(super) fn refine(samples: &[(u32, u32)], clusters: Clusters) -> BTreeMap<u32, u32> {
    let Clusters {
        mut centres,
        by_bin,
    } = clusters;
    let points: Vec<_> = samples.iter().map(|&(rgb, _)| hct::lab(rgb)).collect();
    let size = centres.len();
    let mut labels = assignments(points.len(), size);
    let mut neighbours = vec![vec![(0., 0); size]; size];
    let mut counts = vec![0u32; size];
    let mut sums = vec![[0.; 3]; size];
    let mut lower_bounds = vec![0.; samples.len()];
    let mut travel = 0.;
    for step in 0..100 {
        for (i, row) in neighbours.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate() {
                *entry = (distance_squared(centres[i], centres[j]), j);
            }
            // Nonnegative distances have the same order as their bit patterns.
            row.sort_unstable_by_key(|&(distance, _)| distance.to_bits());
        }
        let mut moved = false;
        for (i, (&point, label)) in points.iter().zip(&mut labels).enumerate() {
            let previous = distance_squared(point, centres[*label]).sqrt();
            if previous <= MIN_IMPROVEMENT {
                continue;
            }
            // No centre can have approached by more than the sum of the
            // largest shifts since this point's last search. Recheck near ties.
            let lower = lower_bounds[i] - travel;
            if previous - lower < MIN_IMPROVEMENT - 1e-9 {
                continue;
            }

            // The Wu box guides the search only. Keep the seeded label for
            // the reference algorithm's minimum-improvement test.
            let anchor = if step == 0 {
                let [_, r, g, b] = samples[i].0.to_be_bytes();
                usize::from(by_bin[bin_index(r, g, b)])
            } else {
                *label
            };
            let (next, best) = nearest(point, anchor, &centres, &neighbours[anchor]);
            lower_bounds[i] = best + travel;
            if previous - best > MIN_IMPROVEMENT {
                *label = next;
                moved = true;
            }
        }
        if !moved && step > 0 {
            break;
        }
        counts.fill(0);
        sums.fill([0.; 3]);
        for ((&point, &label), &(_, count)) in points.iter().zip(&labels).zip(samples) {
            counts[label] += count;
            for (sum, x) in sums[label].iter_mut().zip(point) {
                *sum += x * f64::from(count);
            }
        }
        let mut largest_shift = 0_f64;
        for (i, centre) in centres.iter_mut().enumerate() {
            let next = if counts[i] == 0 {
                [0.; 3]
            } else {
                sums[i].map(|v| v / f64::from(counts[i]))
            };
            largest_shift = largest_shift.max(distance_squared(*centre, next));
            *centre = next;
        }
        travel += largest_shift.sqrt();
    }
    let mut colours = BTreeMap::new();
    for (centre, count) in centres.into_iter().zip(counts) {
        if count > 0 {
            *colours.entry(hct::from_lab(centre)).or_default() += count;
        }
    }
    colours
}
