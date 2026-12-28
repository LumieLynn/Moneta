use crate::{Mode, channels, hct::Hct, quantise};

#[derive(Clone, Copy)]
pub struct Analysis {
    pub seed: u32,
    colourfulness: f64,
    tone: f64,
}

impl Analysis {
    pub fn seed(seed: u32) -> Self {
        let (r, g, b, _) = channels(seed);
        let rg = f64::from(r) - f64::from(g);
        let yb = 0.5 * (f64::from(r) + f64::from(g)) - f64::from(b);
        Self {
            seed,
            colourfulness: 0.3 * (rg * rg + yb * yb).sqrt(),
            tone: Hct::new(seed).tone,
        }
    }

    pub fn analyse_rgba(pixels: &[[u8; 4]]) -> Result<Self, String> {
        Self::from_samples(&quantise::samples(pixels))
    }

    pub(crate) fn from_samples(samples: &[(u32, u32)]) -> Result<Self, String> {
        if samples.is_empty() {
            return Err("no opaque wallpaper colours found".into());
        }
        let mut total = 0.;
        let mut sums = [0.; 5];
        for &(pixel, count) in samples {
            let [_, r, g, b] = pixel.to_be_bytes().map(f64::from);
            let rg = r - g;
            let yb = (r + g) / 2. - b;
            let weight = f64::from(count);
            total += weight;
            for (sum, component) in sums.iter_mut().zip([r, g, b, rg * rg, yb * yb]) {
                *sum += weight * component;
            }
        }
        let [r, g, b, rg2, yb2] = sums.map(|v| v / total);
        let rg = (r - g).powi(2);
        let yb = ((r + g) / 2. - b).powi(2);
        let spread = ((rg2 - rg).max(0.) + (yb2 - yb).max(0.)).sqrt();
        let mean = u32::from_be_bytes([255, r.round() as u8, g.round() as u8, b.round() as u8]);
        Ok(Self {
            seed: quantise::seed(samples),
            colourfulness: spread + 0.3 * (rg + yb).sqrt(),
            tone: Hct::new(mean).tone,
        })
    }

    pub fn flavour(self) -> &'static str {
        if self.colourfulness < 10.0 {
            "neutral"
        } else if self.colourfulness < 20.0 {
            "content"
        } else {
            "tonalspot"
        }
    }

    pub fn mode(self) -> Mode {
        if self.tone > 60.0 {
            Mode::Light
        } else {
            Mode::Dark
        }
    }
}
