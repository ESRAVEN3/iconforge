//! # iconforge
//!
//! Turn any logo into a macOS Big Sur style app icon: a squircle tile in the
//! brand colour with the app's symbol on top, a soft shadow and a glassy
//! gloss. The style is chosen automatically by looking at the logo, and every
//! choice can be overridden.
//!
//! ```no_run
//! let logo = image::open("logo.png").unwrap().to_rgba8();
//! let style = iconforge::auto_style(&logo);
//! let icon = iconforge::render(&logo, &style, 1024);
//! icon.save("icon.png").unwrap();
//! std::fs::write("icon.ico", iconforge::ico::encode(&icon).unwrap()).unwrap();
//! ```

mod analyze;
mod color;
pub mod glyph;
pub mod ico;
mod render;

pub use analyze::{Analysis, analyze, auto_style};
pub use color::{ParseColorError, Rgb};
pub use glyph::Zone;
pub use render::{render, squircle};

/// How the symbol is taken from the logo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlyphMode {
    /// The white parts of the logo, drawn in white (a white symbol on a badge).
    Light,
    /// The dark parts, drawn in `Style::ink` (dark text on a bright colour).
    Dark,
    /// The bright parts, in their own colours (a neon symbol on black).
    Bright,
    /// The whole logo shape, in white.
    Silhouette,
    /// The logo as it is, smaller, on a soft tint.
    Art,
    /// The logo as it is, covering the whole tile (photos, game art).
    Cover,
}

impl GlyphMode {
    /// All modes, in the order they are documented.
    pub const ALL: [Self; 6] = [
        Self::Light,
        Self::Dark,
        Self::Bright,
        Self::Silhouette,
        Self::Art,
        Self::Cover,
    ];

    /// Lower-case name used on the command line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Bright => "bright",
            Self::Silhouette => "silhouette",
            Self::Art => "art",
            Self::Cover => "cover",
        }
    }
}

impl std::str::FromStr for GlyphMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(s))
            .ok_or_else(|| format!("unknown mode `{s}`"))
    }
}

/// Everything that decides how an icon looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub mode: GlyphMode,
    /// Tile colour at the top (or top-left when `diagonal`).
    pub top: Rgb,
    /// Tile colour at the bottom (or bottom-right when `diagonal`).
    pub bottom: Rgb,
    pub diagonal: bool,
    /// Side of the symbol as a share of the tile.
    pub glyph_size: f32,
    /// Keep only a circle of this share of the logo's radius (1 keeps all).
    pub circle: f32,
    /// Keep only this part of the logo.
    pub zone: Zone,
    /// Colour of the symbol in [`GlyphMode::Dark`].
    pub ink: Rgb,
    /// Scale with hard edges, for pixel art.
    pub pixelated: bool,
    /// Draw a strip of grass at the bottom of the tile.
    pub ground: bool,
}
