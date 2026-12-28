//! Material phone roles for one seed and standard contrast.
use crate::{
    hct::{Hct, lightness, luminance},
    tonal::{self, Tonal, yellow},
};
use std::collections::BTreeMap;

const KEYS: [&str; 6] = [
    "primaryPaletteKeyColour",
    "secondaryPaletteKeyColour",
    "tertiaryPaletteKeyColour",
    "neutralPaletteKeyColour",
    "neutralVariantPaletteKeyColour",
    "errorPaletteKeyColour",
];
const SURFACES: [&str; 16] = [
    "background",
    "onBackground",
    "surface",
    "surfaceDim",
    "surfaceBright",
    "surfaceContainerLowest",
    "surfaceContainerLow",
    "surfaceContainer",
    "surfaceContainerHigh",
    "surfaceContainerHighest",
    "onSurface",
    "onSurfaceVariant",
    "outline",
    "outlineVariant",
    "inverseSurface",
    "inverseOnSurface",
];
const ACCENTS: [[&str; 4]; 4] = [
    [
        "primary",
        "onPrimary",
        "primaryContainer",
        "onPrimaryContainer",
    ],
    [
        "secondary",
        "onSecondary",
        "secondaryContainer",
        "onSecondaryContainer",
    ],
    [
        "tertiary",
        "onTertiary",
        "tertiaryContainer",
        "onTertiaryContainer",
    ],
    ["error", "onError", "errorContainer", "onErrorContainer"],
];
const FIXED: [[&str; 4]; 3] = [
    [
        "primaryFixed",
        "primaryFixedDim",
        "onPrimaryFixed",
        "onPrimaryFixedVariant",
    ],
    [
        "secondaryFixed",
        "secondaryFixedDim",
        "onSecondaryFixed",
        "onSecondaryFixedVariant",
    ],
    [
        "tertiaryFixed",
        "tertiaryFixedDim",
        "onTertiaryFixed",
        "onTertiaryFixedVariant",
    ],
];

pub fn roles() -> impl Iterator<Item = &'static str> {
    KEYS.into_iter()
        .chain(SURFACES)
        .chain(ACCENTS.into_iter().flatten())
        .chain(FIXED.into_iter().flatten())
        .chain(["inversePrimary"])
}

fn ratio(a: f64, b: f64) -> f64 {
    (luminance(a.max(b)) + 5.) / (luminance(a.min(b)) + 5.)
}

fn foreground(bg: f64, contrast: f64) -> f64 {
    let base = luminance(bg) + 5.;
    let light = (lightness(base * contrast - 5.) + 0.4).min(100.);
    let dark = (lightness(base / contrast - 5.) - 0.4).max(0.);
    let (lr, dr) = (ratio(bg, light), ratio(bg, dark));
    let prefer_light = if bg.round() < 60. {
        lr >= contrast || lr >= dr || ((lr - dr).abs() < 0.1 && dr < contrast)
    } else {
        dr < contrast && lr > dr
    };
    if prefer_light { light } else { dark }
}

fn ensure(tone: f64, bg: f64, contrast: f64) -> f64 {
    if ratio(tone, bg) < contrast {
        foreground(bg, contrast)
    } else {
        tone
    }
}

fn adjust(tone: f64) -> f64 {
    if tone >= 57. {
        tone.max(65.)
    } else {
        tone.min(49.)
    }
}

struct Scheme<'a> {
    source: Hct,
    variant: &'a str,
    dark: bool,
    surface: f64,
    inverse: f64,
}

impl Scheme<'_> {
    fn choose(&self, night: f64, day: f64) -> f64 {
        if self.dark { night } else { day }
    }

    fn surfaces(&self, n: &Tonal, alt: &Tonal) -> [u32; 16] {
        let night = self.dark;
        let cmf = self.variant == "cmf";
        let yellow = yellow(n.hue) && !cmf;
        let vibrant = self.variant == "vibrant";
        // Multipliers for foreground, highest surface and the four containers.
        let [fg, strong, low, medium, high, highest] = match self.variant {
            "neutral" => [2.2, 2.5, 1.3, 1.6, 1.9, 2.2],
            "tonalspot" | "cmf" => [1.7, 1.7, 1.25, 1.4, 1.5, 1.7],
            "expressive" if yellow => [self.choose(3., 2.3), 2.7, 1.3, 1.6, 1.95, 2.3],
            "expressive" => [1.6, 1.75, 1.15, 1.3, 1.45, 1.6],
            "vibrant" => [1., 1.36, 1.08, 1.15, 1.22, 1.29],
            _ => {
                let c = |a, b| n.colour(self.choose(a, b));
                let v = |a, b| alt.colour(self.choose(a, b));
                return [
                    c(6., 98.),
                    c(90., 10.),
                    c(6., 98.),
                    c(6., 87.),
                    c(24., 98.),
                    c(4., 100.),
                    c(10., 96.),
                    c(12., 94.),
                    c(17., 92.),
                    c(22., 90.),
                    c(90., 10.),
                    v(80., 30.),
                    v(60., 50.),
                    v(30., 80.),
                    c(90., 20.),
                    c(20., 95.),
                ];
            }
        };
        let tint = |tone, multiplier| Tonal::new(n.hue, n.chroma * multiplier).colour(tone);
        let tones = if night {
            [4., 6., 9., 12., 15.]
        } else if yellow {
            [99., 98., 96., 94., 92.]
        } else if vibrant {
            [97., 95., 92., 90., 88.]
        } else {
            [98., 96., 94., 92., 90.]
        };
        let [base, a, b, c, d] = tones;
        let on = if vibrant {
            Tonal::new(n.hue, n.chroma * 1.1).high()
        } else {
            self.surface
        };
        let on = tint(ensure(on, self.surface, self.choose(11., 9.)), fg);
        let main = n.colour(base);
        let strong = tint(self.surface, strong);
        [
            main,
            on,
            main,
            if night { main } else { strong },
            if night { strong } else { main },
            n.colour(self.choose(0., 100.)),
            tint(a, low),
            tint(b, medium),
            tint(c, high),
            tint(d, highest),
            on,
            tint(foreground(self.surface, self.choose(6., 4.5)), fg),
            tint(foreground(self.surface, 3.), fg),
            tint(foreground(self.surface, 1.5), fg),
            tint(self.inverse, if cmf { 1.7 } else { 1. }),
            n.colour(foreground(self.inverse, 7.)),
        ]
    }

    // The fixed accents use light-mode container tones with the current palettes.
    fn container(&self, index: usize, p: &Tonal, dark: bool) -> f64 {
        let bound: f64 = if (170.0..207.).contains(&p.hue) {
            88.
        } else {
            93.
        };
        let source = self.source;
        match (self.variant, index, dark) {
            ("cmf", 0, false) if source.chroma <= 12. => 90.,
            ("cmf", 0 | 2, _) if source.tone > 55. => source.tone.clamp(61., 90.),
            ("cmf", 0, _) => source.tone.clamp(30., 49.),
            ("cmf", 2, _) => source.tone.clamp(20., 49.),
            ("cmf", 1, true) => p.low().clamp(20., 49.),
            ("cmf", 1, false) => p.high().clamp(61., 90.),
            ("cmf", 3, true) => p.low(),
            ("cmf", 3, false) => p.high(),
            ("neutral", 0, true) => 30.,
            ("neutral", 0, false) => 90.,
            ("tonalspot", 0, true) => p.low().clamp(35., 93.),
            ("expressive", 0, false) => p.high().clamp(78., bound.min(90.)),
            ("vibrant", 0, true) => p.low().clamp(66., 93.),
            ("vibrant", 0, false) => p.high().clamp(66., bound),
            (_, 0 | 3, true) => p.low().clamp(30., 93.),
            (_, 0 | 3, false) => p.high().min(90.),
            ("vibrant", 1, true) => p.low().clamp(30., 40.),
            ("vibrant", 1, false) => p.high().clamp(84., 90.),
            ("expressive", 1, true) => 15.,
            ("expressive", 1, false) => p.high().clamp(90., 95.),
            (_, 1, true) => 25.,
            (_, 1, false) => 90.,
            ("expressive", 2, _) => p
                .high()
                .clamp(75., if bound == 88. || dark { bound } else { 100. }),
            ("neutral", 2, false) => p.high().min(96.),
            ("vibrant", 2, false) => p.high().max(72.),
            (_, 2, true) => p.high().min(93.),
            (_, 2, false) => p.high(),
            _ => unreachable!(),
        }
    }

    fn accent(&self, index: usize, p: &Tonal) -> ([f64; 4], [f64; 4]) {
        let cyan = (170.0..207.).contains(&p.hue);
        let cmf = self.variant == "cmf";
        let initial = match (self.variant, index) {
            ("cmf", 0) if self.source.chroma <= 12. => self.choose(80., 40.),
            ("cmf", 0 | 2) => self.source.tone,
            ("cmf", 1) if self.dark => p.low(),
            ("cmf", _) => p.high(),
            ("neutral", 0) => self.choose(80., 40.),
            ("tonalspot", 0) => {
                if self.dark {
                    80.
                } else {
                    p.high()
                }
            }
            ("expressive", 0) if !self.dark => p.high().min(if yellow(p.hue) { 25. } else { 98. }),
            (_, 0) => p.high().min(if cyan { 88. } else { 98. }),
            ("neutral", 1) | (_, 3) => {
                if self.dark {
                    p.low().min(98.)
                } else {
                    p.high()
                }
            }
            ("vibrant", 1) => p.high().min(self.choose(90., 98.)),
            (_, 1) => {
                if self.dark {
                    80.
                } else {
                    p.high()
                }
            }
            ("vibrant" | "expressive", 2) if cyan => p.high().min(88.),
            _ => p.high().min(self.choose(98., 100.)),
        };
        let container = self.container(index, p, self.dark);
        let spaced = if self.dark {
            initial.max(container + 5.)
        } else {
            initial.min(container - 5.)
        };
        let base = adjust(ensure(spaced, self.surface, 4.5));
        let contrast = if index == 3 && !cmf { 4.5 } else { 6. };
        let fixed = self.container(index, p, false);
        let dim = (fixed - 5.).max(0.);
        let bg = if cmf && fixed <= 57. { fixed } else { dim };
        (
            [
                base,
                foreground(base, 6.),
                container,
                foreground(container, contrast),
            ],
            [fixed, dim, foreground(bg, 7.), foreground(bg, 4.5)],
        )
    }

    fn legacy(&self, index: usize, p: &Tonal) -> ([f64; 4], [f64; 4]) {
        let normal = self.choose(80., 40.);
        let on = self.choose(20., 100.);
        let container = self.choose(30., 90.);
        let foreground_tone = self.choose(90., 30.);
        let fixed = [90., 80., 10., 30.];
        if self.variant == "monochrome" {
            let reversed = [40., 30., 100., 90.];
            let high = self.choose(10., 90.);
            let low = self.choose(0., 100.);
            return match index {
                0 => (
                    [self.choose(100., 0.), high, self.choose(85., 25.), low],
                    reversed,
                ),
                1 => (
                    [
                        normal,
                        self.choose(10., 100.),
                        self.choose(30., 85.),
                        self.choose(90., 10.),
                    ],
                    [80., 70., 10., 25.],
                ),
                2 => (
                    [self.choose(90., 25.), high, self.choose(60., 49.), low],
                    reversed,
                ),
                _ => ([normal, on, container, self.choose(90., 10.)], fixed),
            };
        }
        if !matches!(self.variant, "content" | "fidelity") || index == 3 {
            return ([normal, on, container, foreground_tone], fixed);
        }
        let requested = match index {
            0 => self.source.tone,
            1 => p.desired(self.dark),
            _ => tonal::fix(Hct::new(p.colour(self.source.tone))).tone,
        };
        let mut near = requested;
        let mut far = if self.dark {
            normal.max(near + 10.).min(100.)
        } else {
            normal.min(near - 10.).max(0.)
        };
        if (far - near).abs() < 10. {
            near = far + self.choose(-10., 10.);
        }
        if (50.0..60.).contains(&near) {
            near = self.choose(60., 49.);
            far = if self.dark {
                far.max(near + 10.)
            } else {
                far.min(near - 10.)
            };
        } else if (50.0..60.).contains(&far) {
            far = self.choose(60., 49.);
        }
        (
            [
                far,
                ensure(on, far, 7.),
                near,
                ensure(foreground(requested, 4.5), near, 4.5),
            ],
            fixed,
        )
    }
}

pub fn generate(seed: u32, variant: &str, dark: bool) -> BTreeMap<&'static str, u32> {
    let source = Hct::new(seed);
    let palettes = tonal::palettes(seed, source, variant, dark);
    let modern = matches!(
        variant,
        "cmf" | "neutral" | "tonalspot" | "expressive" | "vibrant"
    );
    let surface = if dark {
        18.
    } else if variant != "cmf" && yellow(palettes[3].hue) {
        90.
    } else if variant == "vibrant" {
        85.
    } else {
        87.
    };
    let scheme = Scheme {
        source,
        variant,
        dark,
        surface,
        inverse: if dark { 98. } else { 4. },
    };
    let mut result = BTreeMap::new();
    result.extend(KEYS.into_iter().zip(palettes.iter().map(Tonal::key)));
    result.extend(
        SURFACES
            .into_iter()
            .zip(scheme.surfaces(&palettes[3], &palettes[4])),
    );
    for (index, p) in [0, 1, 2, 5].map(|i| &palettes[i]).into_iter().enumerate() {
        let (accents, fixed) = if modern {
            scheme.accent(index, p)
        } else {
            scheme.legacy(index, p)
        };
        result.extend(ACCENTS[index].into_iter().zip(accents.map(|t| p.colour(t))));
        if let Some(names) = FIXED.get(index) {
            result.extend(names.iter().copied().zip(fixed.map(|t| p.colour(t))));
        }
    }
    let inverse = if modern {
        ensure(palettes[0].high(), scheme.inverse, 6.)
    } else {
        scheme.choose(40., 80.)
    };
    result.insert("inversePrimary", palettes[0].colour(inverse));
    result
}
