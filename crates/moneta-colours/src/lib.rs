//! Generate Caelestia colour roles from opaque sRGB seeds or decoded RGBA pixels.
//! Packed colours use the 0xAARRGGBB representation.
//!
//! ```
//! use moneta_colours::{Analysis, Palette};
//!
//! let image = Analysis::analyse_rgba(&[[41, 98, 255, 255]])?;
//! let palette = Palette::dynamic("dynamic", image.flavour(), image.mode(), image.seed)?;
//! assert_eq!(palette.colours["shadow"], 0xff00_0000);
//! # Ok::<(), String>(())
//! ```

mod analysis;
mod hct;
mod material;
mod palette;
mod quantise;
mod tonal;

pub use analysis::Analysis;
pub use palette::{Mode, Palette, STYLES, VARIANTS, channels, parse_colour, presets};
pub use quantise::PixelAccumulator;
