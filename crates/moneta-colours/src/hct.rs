//! CAM16 hue/chroma and CIE L* tone in the standard Material D65 viewing conditions.
use std::{f64::consts::TAU, sync::LazyLock};

type Triple = [f64; 3];
const LUMA: Triple = [0.2126, 0.7152, 0.0722];
const EPSILON: f64 = 216.0 / 24389.0;
const KAPPA: f64 = 24389.0 / 27.0;

// Combined linear sRGB -> XYZ -> cone responses -> discounting and luminance adaptation.
const CONES: [Triple; 3] = [
    [
        0.001200833568784504,
        0.002389694492170889,
        0.0002795742885861124,
    ],
    [
        0.0005891086651375999,
        0.0029785502573438758,
        0.0003270666104008398,
    ],
    [
        0.00010146692491640572,
        0.0005364214359186694,
        0.0032979401770712076,
    ],
];
const INVERSE: [Triple; 3] = [
    [1373.2198709594231, -1100.4251190754821, -7.278681089101213],
    [-271.815969077903, 559.6580465940733, -32.46047482791194],
    [1.9622899599665666, -57.173814538844006, 308.7233197812385],
];
const AW: f64 = 29.98099719444734;
const NBB: f64 = 1.0169191804458757;
const CZ: f64 = 0.69 * 1.909169568483652;
const ALPHA: f64 = 0.8834525670408592;

fn linear(channel: f64) -> f64 {
    let x = channel / 255.;
    if x <= 0.040449936 {
        x / 12.92 * 100.
    } else {
        ((x + 0.055) / 1.055).powf(2.4) * 100.
    }
}

fn srgb(value: f64) -> f64 {
    let x = value / 100.;
    let y = if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    };
    255. * y
}

fn rgb(colour: u32) -> Triple {
    static TABLE: LazyLock<[f64; 256]> =
        LazyLock::new(|| std::array::from_fn(|i| linear(i as f64)));
    let [_, r, g, b] = colour.to_be_bytes();
    [r, g, b].map(|x| TABLE[x as usize])
}

fn pack(rgb: Triple) -> u32 {
    let [r, g, b] = rgb.map(|c| srgb(c).round() as u8);
    u32::from_be_bytes([255, r, g, b])
}

fn dot(a: Triple, b: Triple) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn luminance(tone: f64) -> f64 {
    if tone > 8. {
        ((tone + 16.) / 116.).powi(3) * 100.
    } else {
        tone / KAPPA * 100.
    }
}

pub fn lightness(y: f64) -> f64 {
    let y = y / 100.;
    if y <= EPSILON {
        KAPPA * y
    } else {
        116. * y.powf(1. / 3.) - 16.
    }
}

pub fn lab(colour: u32) -> Triple {
    let f = |x: f64| {
        if x > EPSILON {
            x.powf(1. / 3.)
        } else {
            (KAPPA * x + 16.) / 116.
        }
    };
    let rgb = rgb(colour);
    let x = f(dot(rgb, [0.41233895, 0.35762064, 0.18051042]) / 95.047);
    let y = f(dot(rgb, LUMA) / 100.);
    let z = f(dot(rgb, [0.01932141, 0.11916382, 0.95034478]) / 108.883);
    [116. * y - 16., 500. * (x - y), 200. * (y - z)]
}

pub fn from_lab([l, a, b]: Triple) -> u32 {
    let inverse = |v: f64| {
        if v.powi(3) > EPSILON {
            v.powi(3)
        } else {
            (116. * v - 16.) / KAPPA
        }
    };
    let fy = (l + 16.) / 116.;
    let xyz = [
        95.047 * inverse(fy + a / 500.),
        luminance(l),
        108.883 * inverse(fy - b / 200.),
    ];
    pack(
        [
            [3.2406, -1.5372, -0.4986],
            [-0.9689, 1.8758, 0.0415],
            [0.0557, -0.2040, 1.0570],
        ]
        .map(|row| dot(xyz, row)),
    )
}

fn responses(rgb: Triple) -> Triple {
    CONES.map(|row| {
        let v = dot(row, rgb);
        let x = v.abs().powf(0.42);
        (400. * x / (x + 27.13)).copysign(v)
    })
}

fn opponent([r, g, b]: Triple) -> (f64, f64) {
    ((11. * r - 12. * g + b) / 11., (r + g - 2. * b) / 9.)
}

fn eccentricity(hue: f64) -> f64 {
    0.25 * ((hue + 2.).cos() + 3.8) * (50000. / 13.) * NBB
}

#[derive(Clone, Copy, Debug)]
pub struct Hct {
    pub hue: f64,
    pub chroma: f64,
    pub tone: f64,
}

impl Hct {
    pub fn new(colour: u32) -> Self {
        let rgb = rgb(colour);
        let cones @ [r, g, b] = responses(rgb);
        let (a, b_axis) = opponent(cones);
        let angle = b_axis.atan2(a);
        let achromatic = (2. * r + g + 0.05 * b) * NBB;
        let j = (achromatic / AW).powf(CZ);
        let t = eccentricity(angle) * (a * a + b_axis * b_axis).sqrt() / (r + g + 1.05 * b + 0.305);
        Self {
            hue: angle.to_degrees().rem_euclid(360.),
            chroma: t.powf(0.9) * ALPHA * j.sqrt(),
            tone: lightness(dot(rgb, LUMA)),
        }
    }

    pub fn argb(self) -> u32 {
        solve(self.hue, self.chroma, self.tone)
    }

    pub fn harmonise(mut self, reference_hue: f64) -> u32 {
        let delta = (reference_hue - self.hue).rem_euclid(360.);
        self.hue += if delta > 180. {
            (delta - 360.) / 2.
        } else {
            delta / 2.
        };
        self.argb()
    }
}

// Newton iteration on CAM16 lightness J for the target luminance Y.
fn exact(hue: f64, chroma: f64, y: f64) -> Option<Triple> {
    let (sin, cos) = hue.sin_cos();
    let eccentricity = eccentricity(hue);
    let mut j = y.sqrt() * 11.;
    for step in 0..5 {
        let normal = j / 100.;
        let t = (chroma / normal.sqrt() / ALPHA).powf(1. / 0.9);
        let p = AW * normal.powf(1. / CZ) / NBB;
        let radius = 23. * (p + 0.305) * t / (23. * eccentricity + 11. * t * cos + 108. * t * sin);
        let a = radius * cos;
        let b = radius * sin;
        let cones = [
            460. * p + 451. * a + 288. * b,
            460. * p - 891. * a - 261. * b,
            460. * p - 220. * a - 6300. * b,
        ]
        .map(|v| {
            let v = v / 1403.;
            (27.13 * v.abs() / (400. - v.abs()))
                .max(0.)
                .powf(1. / 0.42)
                .copysign(v)
        });
        let rgb = INVERSE.map(|row| dot(row, cones));
        let actual = dot(rgb, LUMA);
        if actual <= 0. || rgb.iter().any(|&v| v < 0.) {
            return None;
        }
        if step == 4 || (actual - y).abs() < 0.002 {
            return rgb.iter().all(|&v| v <= 100.01).then_some(rgb);
        }
        j -= (actual - y) * j / (2. * actual);
    }
    None
}

fn angle(rgb: Triple) -> f64 {
    let (a, b) = opponent(responses(rgb));
    b.atan2(a)
}

fn between(start: f64, target: f64, end: f64) -> bool {
    (target - start).rem_euclid(TAU) < (end - start).rem_euclid(TAU)
}

// Intersect the constant-Y plane with the twelve sRGB cube edges. Keep the
// two vertices bracketing the requested hue, then bisect at 8-bit boundaries.
fn boundary(hue: f64, y: f64) -> Triple {
    static PLANES: LazyLock<[f64; 255]> =
        LazyLock::new(|| std::array::from_fn(|i| linear(i as f64 + 0.5)));
    let (mut left, mut right) = ([0.; 3], [0.; 3]);
    let (mut start, mut end) = (0., 0.);
    let mut vertices = 0;
    for axis in 0..3 {
        for edge in 0..4 {
            let mut point = [0.; 3];
            point[(axis + 1) % 3] = (edge / 2) as f64 * 100.;
            point[(axis + 2) % 3] = (edge % 2) as f64 * 100.;
            point[axis] = (y - dot(point, LUMA)) / LUMA[axis];
            if !(0.0..=100.).contains(&point[axis]) {
                continue;
            }
            let h = angle(point);
            if vertices == 0 {
                (left, right, start, end) = (point, point, h, h);
            } else if vertices == 1 || between(start, h, end) {
                if between(start, hue, h) {
                    (right, end) = (point, h);
                } else {
                    (left, start) = (point, h);
                }
            }
            vertices += 1;
        }
    }
    for axis in 0..3 {
        if left[axis] == right[axis] {
            continue;
        }
        let a = srgb(left[axis]) - 0.5;
        let b = srgb(right[axis]) - 0.5;
        let (mut lo, mut hi) = if a < b {
            (a.floor() as i32, b.ceil() as i32)
        } else {
            (a.ceil() as i32, b.floor() as i32)
        };
        while (hi - lo).abs() > 1 {
            let mid = (lo + hi).div_euclid(2);
            let fraction = (PLANES[mid as usize] - left[axis]) / (right[axis] - left[axis]);
            let point = std::array::from_fn(|i| left[i] + (right[i] - left[i]) * fraction);
            let h = angle(point);
            if between(start, hue, h) {
                (right, hi) = (point, mid);
            } else {
                (left, start, lo) = (point, h, mid);
            }
        }
    }
    std::array::from_fn(|i| (left[i] + right[i]) / 2.)
}

pub fn solve(hue: f64, chroma: f64, tone: f64) -> u32 {
    let y = luminance(tone);
    if chroma < 0.0001 || !(0.0001..=99.9999).contains(&tone) {
        return pack([y; 3]);
    }
    let radians = hue.rem_euclid(360.).to_radians();
    pack(exact(radians, chroma, y).unwrap_or_else(|| boundary(radians, y)))
}
