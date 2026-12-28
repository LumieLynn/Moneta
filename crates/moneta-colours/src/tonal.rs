//! Six tonal palettes for Material's single-source phone schemes.
use crate::hct::{Hct, lab, solve};
use std::cell::OnceCell;

pub struct Tonal {
    pub hue: f64,
    pub chroma: f64,
    key: Option<f64>,
    highest: OnceCell<f64>,
    lowest: OnceCell<f64>,
}

pub fn yellow(hue: f64) -> bool {
    (105.0..125.).contains(&hue)
}

impl Tonal {
    pub fn new(hue: f64, chroma: f64) -> Self {
        Self {
            hue: hue.rem_euclid(360.),
            chroma,
            key: None,
            highest: OnceCell::new(),
            lowest: OnceCell::new(),
        }
    }

    pub fn colour(&self, tone: f64) -> u32 {
        if tone == 99. && yellow(self.hue) {
            let bytes = solve(self.hue, self.chroma, 98.).to_be_bytes();
            return u32::from_be_bytes(bytes.map(|x| 128 + x / 2));
        }
        solve(self.hue, self.chroma, tone)
    }

    pub fn key(&self) -> u32 {
        if let Some(tone) = self.key {
            return self.colour(tone);
        }
        // Binary search on either side of T50 for a tone reaching the requested chroma.
        let ceiling = |tone: i32| Hct::new(solve(self.hue, 200., tone as f64)).chroma;
        let (mut low, mut high) = (0i32, 100i32);
        while low < high {
            let mid = (low + high) / 2;
            let current = ceiling(mid);
            if current >= self.chroma - 0.01 {
                if (low - 50).abs() < (high - 50).abs() {
                    high = mid;
                } else if low == mid {
                    break;
                } else {
                    low = mid;
                }
            } else if current < ceiling(mid + 1) {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let rounded = Hct::new(solve(self.hue, self.chroma, low as f64));
        self.colour(rounded.tone)
    }

    fn extreme(&self, descending: bool) -> f64 {
        let mut best = -1.;
        let mut answer = 0.;
        for step in 0..=100 {
            let tone = if descending { 100 - step } else { step } as f64;
            let chroma = Hct::new(solve(self.hue, self.chroma, tone)).chroma;
            if chroma > best {
                best = chroma;
                answer = tone;
            }
            if best >= self.chroma {
                break;
            }
        }
        answer
    }

    pub fn high(&self) -> f64 {
        *self.highest.get_or_init(|| self.extreme(true))
    }
    pub fn low(&self) -> f64 {
        *self.lowest.get_or_init(|| self.extreme(false))
    }

    pub fn desired(&self, dark: bool) -> f64 {
        let mut tone = if dark { 30. } else { 90. };
        let mut peak = Hct::new(self.colour(tone)).chroma;
        while peak < self.chroma && (0.0..=100.).contains(&tone) {
            tone += if dark { 1. } else { -1. };
            let next = Hct::new(solve(self.hue, self.chroma, tone)).chroma;
            if peak > next || (next - self.chroma).abs() < 0.4 {
                break;
            }
            peak = next;
        }
        tone
    }
}

pub fn fix(mut hct: Hct) -> Hct {
    if (90.0..=111.).contains(&hct.hue.round())
        && hct.chroma.round() > 16.
        && hct.tone.round() < 65.
    {
        hct.tone = 70.;
        return Hct::new(hct.argb());
    }
    hct
}

fn temperature(colour: u32) -> f64 {
    let [_, a, b] = lab(colour);
    -0.5 + 0.02 * a.hypot(b).powf(1.07) * (b.atan2(a) - 50f64.to_radians()).cos()
}

fn relative_hue(seed: u32, source: Hct, complement: bool) -> Tonal {
    let at = |i: usize| solve(i as f64, source.chroma, source.tone);
    let temps: [f64; 361] = std::array::from_fn(|i| temperature(at(i)));
    let index = source.hue.round() as usize;
    let input = temperature(seed);
    let cold = (0..=360)
        .min_by(|&a, &b| temps[a].total_cmp(&temps[b]))
        .unwrap();
    let warm = (0..=360)
        .max_by(|&a, &b| temps[a].total_cmp(&temps[b]))
        .unwrap();
    let span = temps[warm].max(input) - temps[cold];
    let relative = |t: f64| {
        if span <= 0. {
            0.5
        } else {
            (t - temps[cold]) / span
        }
    };
    let mut choice = index;
    if complement && span > 0. {
        let between = |x: f64, a: f64, b: f64| {
            if a < b {
                x >= a && x <= b
            } else {
                x >= a || x <= b
            }
        };
        let cold_hue = Hct::new(at(cold)).hue;
        let warm_hue = if input >= temps[warm] {
            source.hue
        } else {
            Hct::new(at(warm)).hue
        };
        let (start, end) = if between(source.hue, cold_hue, warm_hue) {
            (warm_hue, cold_hue)
        } else {
            (cold_hue, warm_hue)
        };
        let desired = 1. - relative(input);
        let mut error = f64::INFINITY;
        for offset in 0..=360 {
            let h = (start + offset as f64).rem_euclid(360.);
            if !between(h, start, end) {
                continue;
            }
            let i = h.round() as usize;
            let delta = (desired - relative(temps[i])).abs();
            if delta < error {
                choice = i;
                error = delta;
            }
        }
    } else if !complement {
        // Content takes the first clockwise neighbour of six temperature divisions.
        let change = |step: usize| {
            let a = relative(temps[(index + step - 1) % 360]);
            let b = relative(temps[(index + step) % 360]);
            (b - a).abs()
        };
        let target = (1..360).map(change).sum::<f64>() / 6.;
        let mut distance = 0.;
        for step in 1..=360 {
            distance += change(step);
            if distance >= target {
                choice = (index + step) % 360;
                break;
            }
        }
    }
    let key = fix(Hct::new(at(choice)));
    Tonal {
        key: Some(key.tone),
        ..Tonal::new(key.hue, key.chroma)
    }
}

pub fn palettes(seed: u32, source: Hct, variant: &str, dark: bool) -> [Tonal; 6] {
    let (h, c) = (source.hue, source.chroma);
    let band = |bounds: &[u16], values: &[i16]| {
        f64::from(values[bounds.partition_point(|&v| h >= f64::from(v))])
    };
    let error = |chroma| {
        Tonal::new(
            band(
                &[3, 13, 23, 33, 43, 153, 273],
                &[12, 22, 32, 12, 22, 32, 22, 12],
            ),
            chroma,
        )
    };
    let plain = |chroma| Tonal::new(h, chroma);
    let legacy_error = Tonal::new(25., 84.);
    match variant {
        "neutral" => {
            let blue = (250.0..270.).contains(&h);
            let third = h + band(
                &[38, 105, 161, 204, 278, 333],
                &[-32, 26, 10, -39, 24, -15, -32],
            );
            [
                plain(if blue { 12. } else { 8. }),
                plain(if blue { 6. } else { 4. }),
                Tonal::new(third, 20.),
                plain(1.4),
                plain(1.4 * 2.2),
                error(50.),
            ]
        }
        "tonalspot" => {
            let third = h + band(&[20, 71, 161, 333], &[-40, 48, -32, 40, -32]);
            [
                plain(if dark { 26. } else { 32. }),
                plain(16.),
                Tonal::new(third, 28.),
                plain(5.),
                plain(8.5),
                error(60.),
            ]
        }
        "expressive" => {
            let bounds = &[105, 140, 204, 253, 278, 300, 333];
            let second = h + band(bounds, &[-160, 155, -100, 96, -96, -156, -165, -160]);
            let third = h + band(bounds, &[-165, 160, -105, 101, -101, -160, -170, -165]);
            let neutral = h + band(&[71, 124, 253, 278, 300], &[10, 0, 10, 0, 10, 0]);
            let saturation = if !dark {
                18.
            } else if yellow(neutral) {
                6.
            } else {
                14.
            };
            [
                plain(if dark { 36. } else { 48. }),
                Tonal::new(second, if dark { 16. } else { 24. }),
                Tonal::new(third, 48.),
                Tonal::new(neutral, saturation),
                Tonal::new(
                    neutral,
                    saturation * if yellow(neutral) { 1.6 } else { 2.3 },
                ),
                error(64.),
            ]
        }
        "vibrant" => {
            let second = h + band(&[38, 105, 140, 333], &[-14, 10, -14, 10, -14]);
            let third = h + band(
                &[38, 71, 105, 140, 161, 253, 333],
                &[-72, 35, 24, -24, 62, 50, 62, -72],
            );
            [
                plain(74.),
                Tonal::new(second, 56.),
                Tonal::new(third, 56.),
                Tonal::new(second, 28.),
                Tonal::new(second, 28. * 1.29),
                error(80.),
            ]
        }
        "cmf" => {
            let bounds = [8., 24., 28., 32., 40., 152., 272.];
            let hue = [28., 32., 16., 20., 24., 32., 24., 16.][bounds.partition_point(|&v| h > v)];
            [
                plain(c),
                plain(c / 2.),
                plain(c * 0.75),
                plain(c * 0.2),
                plain(c * 0.2),
                Tonal::new(hue, c.max(50.)),
            ]
        }
        "monochrome" => [
            plain(0.),
            plain(0.),
            plain(0.),
            plain(0.),
            plain(0.),
            legacy_error,
        ],
        "fruitsalad" => [
            Tonal::new(h - 50., 48.),
            Tonal::new(h - 50., 36.),
            plain(36.),
            plain(10.),
            plain(16.),
            legacy_error,
        ],
        "rainbow" => [
            plain(48.),
            plain(16.),
            Tonal::new(h + 60., 24.),
            plain(0.),
            plain(0.),
            legacy_error,
        ],
        "content" | "fidelity" => [
            plain(c),
            plain((c - 32.).max(c / 2.)),
            relative_hue(seed, source, variant == "fidelity"),
            plain(c / 8.),
            plain(c / 8. + 4.),
            legacy_error,
        ],
        _ => unreachable!("validated dynamic flavour"),
    }
}
