// Caelestia palette adjustments adapted from caelestia-dots/lib, GPL-3.0-only.

use std::{collections::BTreeMap, str::FromStr};

use crate::{hct::Hct, material};

pub fn presets() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../data/presets.txt")
        .split("\n\n")
        .filter_map(|table| table.split_once('\n'))
}

pub const VARIANTS: [&str; 10] = [
    "monochrome",
    "neutral",
    "tonalspot",
    "vibrant",
    "expressive",
    "fidelity",
    "content",
    "rainbow",
    "fruitsalad",
    "cmf",
];
pub const STYLES: [&str; 3] = ["dynamic", "dynamic-hard", "dynamic-black"];

const TERMS_DARK: [u32; 16] = [
    0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984, 0x928374,
    0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
];
const TERMS_LIGHT: [u32; 16] = [
    0xfdf9f3, 0xff6188, 0xa9dc76, 0xfc9867, 0xffd866, 0xf47fd4, 0x78dce8, 0x333034, 0x121212,
    0xff6188, 0xa9dc76, 0xfc9867, 0xffd866, 0xf47fd4, 0x78dce8, 0x333034,
];
const NAMED: [&str; 14] = [
    "rosewater",
    "flamingo",
    "pink",
    "mauve",
    "red",
    "maroon",
    "peach",
    "yellow",
    "green",
    "teal",
    "sky",
    "sapphire",
    "blue",
    "lavender",
];
const NAMED_DARK: [u32; 14] = [
    0xf5e0dc, 0xf2cdcd, 0xf5c2e7, 0xcba6f7, 0xf38ba8, 0xeba0ac, 0xfab387, 0xf9e2af, 0xa6e3a1,
    0x94e2d5, 0x89dceb, 0x74c7ec, 0x89b4fa, 0xb4befe,
];
const NAMED_LIGHT: [u32; 14] = [
    0xdc8a78, 0xdd7878, 0xea76cb, 0x8839ef, 0xd20f39, 0xe64553, 0xfe640b, 0xdf8e1d, 0x40a02b,
    0x179299, 0x04a5e5, 0x209fb5, 0x1e66f5, 0x7287fd,
];
const SUCCESS: [(&str, u32, u32); 4] = [
    ("success", 0xb5ccba, 0x4f6354),
    ("onSuccess", 0x213528, 0xffffff),
    ("successContainer", 0x374b3e, 0xd1e8d5),
    ("onSuccessContainer", 0xd1e9d6, 0x0c1f13),
];
const KDE: [(&str, u32); 5] = [
    ("klink", 0x2980b9),
    ("kvisited", 0x9b59b6),
    ("knegative", 0xda4453),
    ("kneutral", 0xf67400),
    ("kpositive", 0x27ae60),
];
const SURFACES: [&str; 9] = [
    "background",
    "surface",
    "surfaceDim",
    "surfaceBright",
    "surfaceContainerLowest",
    "surfaceContainerLow",
    "surfaceContainer",
    "surfaceContainerHigh",
    "surfaceContainerHighest",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

impl FromStr for Mode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "dark" => Ok(Self::Dark),
            "light" => Ok(Self::Light),
            _ => Err(format!("unknown mode {value:?}, expected light or dark")),
        }
    }
}

fn shift(colour: u32, dark: bool, amount: f64) -> u32 {
    let mut hct = Hct::new(colour);
    let delta = if dark {
        -hct.tone * amount
    } else {
        (100.0 - hct.tone) * amount
    };
    hct.chroma += delta / 5.;
    hct.tone += delta;
    hct.argb()
}

fn grayscale(colour: u32, dark: bool) -> u32 {
    let shifted = if dark {
        shift(colour, false, 0.65)
    } else {
        shift(colour, true, 0.35)
    };
    let mut hct = Hct::new(shifted);
    hct.chroma = 0.;
    hct.argb()
}

fn neutral(colour: u32, flavour: &str) -> u32 {
    if flavour != "neutral" {
        return colour;
    }
    let mut hct = Hct::new(colour);
    hct.chroma -= 15.;
    hct.argb()
}

fn adjusted(colour: u32, reference: f64, flavour: &str, dark: bool, boost: f64) -> u32 {
    let colour = opaque(colour);
    if flavour == "monochrome" {
        return grayscale(colour, dark);
    }
    let mut blend = Hct::new(Hct::new(colour).harmonise(reference));
    blend.tone *= 1.0 + boost;
    neutral(blend.argb(), flavour)
}

fn opaque(rgb: u32) -> u32 {
    rgb | 0xff00_0000
}

pub fn channels(colour: u32) -> (u8, u8, u8, u8) {
    let [a, r, g, b] = colour.to_be_bytes();
    (r, g, b, a)
}

pub fn parse_colour(value: &str) -> Result<u32, String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(opaque(u32::from_str_radix(hex, 16).unwrap()));
    }
    Err(format!("expected a six-digit RGB colour, got {value:?}"))
}

#[derive(Clone)]
pub struct Palette {
    pub name: String,
    pub flavour: String,
    pub mode: Mode,
    pub colours: BTreeMap<String, u32>,
}

impl Palette {
    fn new(name: &str, flavour: &str, mode: Mode, mut colours: BTreeMap<String, u32>) -> Self {
        // Material uses tone 0 for shadows in both modes. The 95-role Caelestia
        // tables omit this role, but some consumers read it from the scheme.
        colours.entry("shadow".into()).or_insert(opaque(0));
        Self {
            name: name.into(),
            flavour: flavour.into(),
            mode,
            colours,
        }
    }

    pub fn dynamic(style: &str, flavour: &str, mode: Mode, seed: u32) -> Result<Self, String> {
        if !VARIANTS.contains(&flavour) {
            return Err(format!("unknown flavour {flavour:?}"));
        }
        if !STYLES.contains(&style) {
            return Err(format!("unknown scheme {style:?}"));
        }
        let dark = mode == Mode::Dark;
        if !dark && style == "dynamic-black" {
            return Err("dynamic-black requires dark mode".into());
        }

        let core = material::generate(seed, flavour, dark);
        let mut colours: BTreeMap<String, u32> = core
            .iter()
            .map(|(&name, &colour)| (name.into(), neutral(colour, flavour)))
            .collect();
        let key = Hct::new(core["primaryPaletteKeyColour"]).hue;
        let primary = Hct::new(core["primary"]).hue;
        let selection = Hct::new(core["onPrimaryFixedVariant"]).hue;
        for (role, night, day) in SUCCESS {
            let colour = opaque(if dark { night } else { day });
            colours.insert(
                role.into(),
                if flavour == "monochrome" {
                    grayscale(colour, dark)
                } else {
                    neutral(colour, flavour)
                },
            );
        }
        let term = if dark { TERMS_DARK } else { TERMS_LIGHT };
        let direction = if dark { 1. } else { -1. };
        for (index, colour) in term.into_iter().enumerate() {
            let boost = if index < 8 { 0.35 } else { 0.2 } * direction;
            colours.insert(
                format!("term{index}"),
                adjusted(colour, key, flavour, dark, boost),
            );
        }
        for (role, colour) in NAMED
            .into_iter()
            .zip(if dark { NAMED_DARK } else { NAMED_LIGHT })
        {
            colours.insert(
                role.into(),
                adjusted(colour, key, flavour, dark, if dark { 0.05 } else { -0.2 }),
            );
        }
        for (role, colour) in KDE {
            colours.insert(role.into(), adjusted(colour, primary, flavour, dark, 0.1));
            colours.insert(
                format!("{role}Selection"),
                adjusted(colour, selection, flavour, dark, 0.1),
            );
        }

        if style != "dynamic" {
            for (role, amount) in SURFACES
                .into_iter()
                .map(|role| (role, 0.6))
                .chain([("term0", 0.8)])
            {
                let value = colours.get_mut(role).unwrap();
                *value = shift(*value, dark, if dark { amount } else { 0.4 });
            }
            if style == "dynamic-black" {
                for role in ["surface", "background", "term0"] {
                    *colours.get_mut(role).unwrap() = opaque(0);
                }
            }
        }
        Ok(Self::new(style, flavour, mode, colours))
    }

    pub fn preset(id: &str) -> Result<Self, String> {
        let (name, rest) = id
            .split_once('/')
            .ok_or("preset must be name/flavour/mode")?;
        let (flavour, mode) = rest
            .split_once('/')
            .ok_or("preset must be name/flavour/mode")?;
        let (_, data) = presets()
            .find(|(key, _)| *key == id)
            .ok_or_else(|| format!("unknown preset {id:?}; see moneta list"))?;
        Self::from_text(name, flavour, mode.parse()?, data)
    }

    pub fn from_text(name: &str, flavour: &str, mode: Mode, source: &str) -> Result<Self, String> {
        let mut colours = BTreeMap::new();
        for (index, line) in source.lines().enumerate() {
            let number = index + 1;
            let line = line.split_once("//").map_or(line, |(text, _)| text).trim();
            if line.is_empty() {
                continue;
            }
            let mut fields = line.split_whitespace();
            let (Some(role), Some(hex), None) = (fields.next(), fields.next(), fields.next())
            else {
                return Err(format!("line {number}: expected ROLE RRGGBB"));
            };
            if !role
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            {
                return Err(format!("line {number}: invalid colour role {role:?}"));
            }
            let colour = parse_colour(hex).map_err(|e| format!("line {number}: {e}"))?;
            if colours.insert(role.into(), colour).is_some() {
                return Err(format!("line {number}: duplicate colour role {role:?}"));
            }
        }
        for role in material::roles()
            .chain(SUCCESS.map(|entry| entry.0))
            .chain(NAMED)
        {
            if !colours.contains_key(role) {
                return Err(format!("scheme is missing colour {role}"));
            }
        }
        for role in (0..16).map(|index| format!("term{index}")).chain(
            KDE.into_iter()
                .flat_map(|(role, _)| [role.to_owned(), format!("{role}Selection")]),
        ) {
            if !colours.contains_key(&role) {
                return Err(format!("scheme is missing colour {role}"));
            }
        }
        Ok(Self::new(name, flavour, mode, colours))
    }
}
