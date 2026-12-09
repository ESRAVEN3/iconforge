//! Looks at a logo and decides how to redesign it.

use std::collections::HashSet;

use image::RgbaImage;

use crate::color::{luma, saturation};
use crate::glyph::{Zone, content_bounds};
use crate::{GlyphMode, Rgb, Style};

/// What the analysis measured, kept for `--explain` output and tests.
#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    /// Share of the content box covered by opaque pixels.
    pub coverage: f32,
    /// Share of opaque pixels that are near white.
    pub light: f32,
    /// Share of opaque pixels that are near black.
    pub dark: f32,
    /// Share of opaque pixels that are clearly coloured.
    pub colored: f32,
    /// Share of the coloured pixels that sit around the dominant hue.
    pub hue_share: f32,
    /// Number of distinct colours (quantised to 5 bits per channel).
    pub palette: usize,
    /// The brand colour: the average of the dominant hue, if any.
    pub brand: Option<Rgb>,
    /// The strongest colour clearly apart from the brand one, if any.
    pub second: Option<Rgb>,
    /// Spread (standard deviation) of brightness over the coloured pixels:
    /// low for flat logos, high for shaded or detailed ones.
    pub tone_spread: f32,
    /// The source is tiny, so it is probably pixel art.
    pub tiny: bool,
    /// The content is round (covers about π/4 of its box).
    pub round: bool,
}

/// Above this brightness spread a logo has inner detail a silhouette would
/// erase (a chart, a shaded folder), so it is kept as art instead.
const SILHOUETTE_MAX_SPREAD: f32 = 0.14;

const CHARCOAL_TOP: Rgb = Rgb::new(0x47, 0x47, 0x50);
const CHARCOAL_BOTTOM: Rgb = Rgb::new(0x0e, 0x0e, 0x12);

/// Measures the logo.
#[must_use]
pub fn analyze(img: &RgbaImage) -> Analysis {
    let (w, h) = img.dimensions();
    let (bx, by, bw, bh) = content_bounds(img, 20).unwrap_or((0, 0, w.max(1), h.max(1)));

    let mut opaque = 0u32;
    let (mut light, mut dark, mut colored) = (0u32, 0u32, 0u32);
    let mut hues = [0f32; 36];
    let mut palette = HashSet::new();
    let (mut luma_sum, mut luma_sq) = (0f64, 0f64);
    for y in by..by + bh {
        for x in bx..bx + bw {
            let p = img.get_pixel(x, y);
            if p[3] < 128 {
                continue;
            }
            opaque += 1;
            let (r, g, b) = (p[0], p[1], p[2]);
            palette
                .insert((u16::from(r >> 3) << 10) | (u16::from(g >> 3) << 5) | u16::from(b >> 3));
            let (l, s) = (luma(r, g, b), saturation(r, g, b));
            if l > 0.8 && s < 0.25 {
                light += 1;
            } else if l < 0.2 && (s < 0.4 || l < 0.06) {
                // Black or charcoal; deep but saturated colours (navy, purple) are not.
                dark += 1;
            }
            if s > 0.35 && l > 0.12 {
                colored += 1;
                luma_sum += f64::from(l);
                luma_sq += f64::from(l * l);
                let (hue, _, _) = Rgb::new(r, g, b).to_hsl();
                hues[(hue / 10.0) as usize % 36] += s;
            }
        }
    }

    let total = opaque.max(1) as f32;
    let (brand, second, hue_share) = brand_colours(img, (bx, by, bw, bh), &hues, colored);
    let coverage = opaque as f32 / (bw * bh) as f32;
    Analysis {
        coverage,
        light: light as f32 / total,
        dark: dark as f32 / total,
        colored: colored as f32 / total,
        hue_share,
        palette: palette.len(),
        brand,
        second,
        tone_spread: {
            let n = f64::from(colored.max(1));
            let mean = luma_sum / n;
            (luma_sq / n - mean * mean).max(0.0).sqrt() as f32
        },
        // Tiny, or blown up with hard edges: pixel art has no anti-aliasing,
        // so it is drawn with a handful of colours.
        tiny: w.max(h) <= 64 || (palette.len() <= 64 && block_size(img, (bx, by, bw, bh)) >= 2),
        round: (0.72..0.84).contains(&coverage) && bw.abs_diff(bh) * 10 <= bw.max(bh),
    }
}

/// Size of the blocks of pixel art blown up with nearest-neighbour scaling:
/// the greatest common divisor of every run of identical pixels along the
/// rows and columns. Anything drawn with anti-aliasing gives 1.
fn block_size(img: &RgbaImage, b: (u32, u32, u32, u32)) -> u32 {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let mut g = 0;
    let mut run = |len: u32| g = gcd(g, len);
    for y in b.1..b.1 + b.3 {
        let mut len = 1;
        for x in b.0 + 1..b.0 + b.2 {
            if img.get_pixel(x, y) == img.get_pixel(x - 1, y) {
                len += 1;
            } else {
                run(len);
                len = 1;
            }
        }
        run(len);
    }
    for x in b.0..b.0 + b.2 {
        let mut len = 1;
        for y in b.1 + 1..b.1 + b.3 {
            if img.get_pixel(x, y) == img.get_pixel(x, y - 1) {
                len += 1;
            } else {
                run(len);
                len = 1;
            }
        }
        run(len);
    }
    g
}

/// Distance between two 10° hue bins, around the circle.
fn bin_distance(a: usize, b: usize) -> usize {
    a.abs_diff(b).min(36 - a.abs_diff(b))
}

/// The brand colour (average of the pixels around the strongest hue), a
/// second colour well apart from it, and the share of coloured pixels that
/// belong to the brand hue.
fn brand_colours(
    img: &RgbaImage,
    b: (u32, u32, u32, u32),
    hues: &[f32; 36],
    colored: u32,
) -> (Option<Rgb>, Option<Rgb>, f32) {
    if colored == 0 {
        return (None, None, 0.0);
    }
    // Strongest window of three neighbouring 10° bins.
    let window = |i: usize| hues[(i + 35) % 36] + hues[i] + hues[(i + 1) % 36];
    let best = (0..36)
        .max_by(|&a, &b| window(a).total_cmp(&window(b)))
        .unwrap_or(0);
    let other = (0..36)
        .filter(|&i| bin_distance(i, best) >= 4)
        .max_by(|&a, &b| window(a).total_cmp(&window(b)))
        .filter(|&i| window(i) > window(best) * 0.25);

    // Running sums for the brand hue and the second one.
    let mut sums = [([0f64; 3], 0u32); 2];
    for y in b.1..b.1 + b.3 {
        for x in b.0..b.0 + b.2 {
            let p = img.get_pixel(x, y);
            let (l, s) = (luma(p[0], p[1], p[2]), saturation(p[0], p[1], p[2]));
            if p[3] < 128 || s <= 0.35 || l <= 0.12 {
                continue;
            }
            let (hue, _, _) = Rgb::new(p[0], p[1], p[2]).to_hsl();
            let bin = (hue / 10.0) as usize % 36;
            let slot = if bin_distance(bin, best) <= 1 {
                0
            } else if other.is_some_and(|o| bin_distance(bin, o) <= 1) {
                1
            } else {
                continue;
            };
            for (acc, v) in sums[slot].0.iter_mut().zip([p[0], p[1], p[2]]) {
                *acc += f64::from(v);
            }
            sums[slot].1 += 1;
        }
    }
    let average = |(sum, n): ([f64; 3], u32)| {
        (n > 0).then(|| {
            let avg = |v: f64| (v / f64::from(n)).round() as u8;
            Rgb::new(avg(sum[0]), avg(sum[1]), avg(sum[2]))
        })
    };
    (
        average(sums[0]),
        average(sums[1]),
        sums[0].1 as f32 / colored as f32,
    )
}

/// Gradient for a tile in the brand colour.
fn brand_gradient(brand: Rgb) -> (Rgb, Rgb) {
    let (_, _, l) = brand.to_hsl();
    // Very light brand colours would wash out a white symbol: darken them.
    let base = if l > 0.72 {
        brand.shift_lightness(0.62 - l)
    } else {
        brand
    };
    (base.shift_lightness(0.07), base.shift_lightness(-0.12))
}

impl Analysis {
    /// Picks a style for this logo, with a short reason for the choice.
    #[must_use]
    pub fn style(&self) -> (Style, &'static str) {
        let mut style = Style::default();
        let brand = self.brand;

        // Edge to edge and either very rich or spread over many hues: a painting.
        let painted = self.palette > 800 || (self.palette > 400 && self.hue_share < 0.5);
        if self.coverage > 0.92 && painted && !self.tiny {
            style.mode = GlyphMode::Cover;
            return (style, "full-bleed artwork: it covers the whole tile");
        }
        if self.tiny && self.palette < 400 {
            style.mode = GlyphMode::Art;
            style.pixelated = true;
            style.glyph_size = 0.6;
            style.top = Rgb::new(0xa6, 0xe1, 0xff);
            style.bottom = Rgb::new(0x58, 0xae, 0xea);
            style.ground = true;
            return (style, "pixel art: kept crisp on a sky with grass");
        }
        if let Some(b) = brand
            && self.dark > 0.45
            && self.colored > 0.1
            && b.luma() > 0.4
            && !self.round
        {
            style.mode = GlyphMode::Bright;
            (style.top, style.bottom) = (CHARCOAL_TOP, CHARCOAL_BOTTOM);
            return (
                style,
                "bright symbol on black: kept in colour on a dark tile",
            );
        }
        if (0.03..0.6).contains(&self.light)
            && self.colored + self.dark > 0.3
            && self.coverage > 0.6
        {
            style.mode = GlyphMode::Light;
            (style.top, style.bottom, style.diagonal) = match (brand, self.second) {
                (Some(a), Some(b)) if self.colored > 0.15 && self.hue_share < 0.6 => {
                    (brand_gradient(a).0, brand_gradient(b).1, true)
                }
                (Some(b), _) if self.colored > 0.15 => {
                    let (t, bo) = brand_gradient(b);
                    (t, bo, false)
                }
                _ => (CHARCOAL_TOP, CHARCOAL_BOTTOM, false),
            };
            if self.round {
                style.circle = 0.86;
            }
            return (
                style,
                "white symbol on a coloured badge: symbol in white on the brand colour",
            );
        }
        if let Some(b) = brand
            && self.dark > 0.12
            && self.colored > 0.45
            && b.luma() > 0.5
        {
            style.mode = GlyphMode::Dark;
            (style.top, style.bottom) = (b.shift_lightness(0.1), b.shift_lightness(-0.05));
            style.ink = b.mix(Rgb::BLACK, 0.82);
            return (
                style,
                "dark symbol on a bright colour: symbol in deep ink on the brand colour",
            );
        }
        if let Some(b) = brand
            && self.hue_share > 0.75
            && self.palette < 1500
            && self.tone_spread < SILHOUETTE_MAX_SPREAD
        {
            style.mode = GlyphMode::Silhouette;
            (style.top, style.bottom) = brand_gradient(b);
            return (style, "single-colour logo: white silhouette on its colour");
        }
        let base = brand.unwrap_or(Rgb::new(0x8a, 0xa4, 0xc8));
        style.mode = GlyphMode::Art;
        style.glyph_size = 0.66;
        (style.top, style.bottom) = (base.mix(Rgb::WHITE, 0.85), base.mix(Rgb::WHITE, 0.6));
        (
            style,
            "detailed multi-colour logo: kept as is on a soft tint",
        )
    }
}

/// Convenience: analyse and pick a style.
#[must_use]
pub fn auto_style(img: &RgbaImage) -> Style {
    analyze(img).style().0
}

impl Default for Style {
    fn default() -> Self {
        Self {
            mode: GlyphMode::Light,
            top: Rgb::new(0x79, 0x83, 0xff),
            bottom: Rgb::new(0x44, 0x50, 0xd6),
            diagonal: false,
            glyph_size: 0.58,
            circle: 1.0,
            zone: Zone::FULL,
            ink: Rgb::WHITE,
            pixelated: false,
            ground: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn disc(size: u32, f: impl Fn(f32, f32) -> Rgba<u8>) -> RgbaImage {
        let c = size as f32 / 2.0;
        RgbaImage::from_fn(size, size, |x, y| {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            if dx * dx + dy * dy <= c * c {
                f(dx / c, dy / c)
            } else {
                Rgba([0, 0, 0, 0])
            }
        })
    }

    #[test]
    fn white_symbol_on_round_badge_becomes_light_on_brand() {
        let img = disc(200, |x, y| {
            if x.abs() < 0.3 && y.abs() < 0.3 {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([88, 101, 242, 255])
            }
        });
        let a = analyze(&img);
        let (style, _) = a.style();
        assert_eq!(style.mode, GlyphMode::Light);
        assert!(a.round);
        assert!((style.circle - 0.86).abs() < 1e-6);
        assert!(style.top.b > style.top.r, "keeps the blue: {}", style.top);
    }

    #[test]
    fn single_colour_shape_becomes_a_silhouette() {
        let img = disc(200, |x, _| {
            if x < 0.2 {
                Rgba([240, 110, 20, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        assert_eq!(auto_style(&img).mode, GlyphMode::Silhouette);
    }

    #[test]
    fn blown_up_pixel_art_is_recognised() {
        // A 16x16 sprite scaled 8x with hard edges.
        let img = RgbaImage::from_fn(128, 128, |x, y| {
            let (px, py) = (x / 8, y / 8);
            match (px + py * 3) % 4 {
                0 => Rgba([0, 0, 0, 0]),
                1 => Rgba([220, 160, 60, 255]),
                2 => Rgba([200, 40, 30, 255]),
                _ => Rgba([250, 230, 120, 255]),
            }
        });
        let style = auto_style(&img);
        assert!(style.pixelated, "{style:?}");
        assert_eq!(block_size(&img, (0, 0, 128, 128)), 8);
    }

    #[test]
    fn photo_like_art_covers_the_tile() {
        let img = RgbaImage::from_fn(200, 200, |x, y| {
            Rgba([
                (x * 7 % 256) as u8,
                (y * 5 % 256) as u8,
                ((x * y) % 256) as u8,
                255,
            ])
        });
        assert_eq!(auto_style(&img).mode, GlyphMode::Cover);
    }

    #[test]
    fn tiny_images_are_treated_as_pixel_art() {
        let img = RgbaImage::from_fn(32, 32, |x, _| {
            if x < 16 {
                Rgba([200, 120, 40, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let style = auto_style(&img);
        assert_eq!(style.mode, GlyphMode::Art);
        assert!(style.pixelated && style.ground);
    }

    #[test]
    fn black_text_on_yellow_becomes_dark_ink() {
        let img = RgbaImage::from_fn(200, 200, |x, y| {
            if (37..161).contains(&x) && (69..131).contains(&y) {
                Rgba([10, 10, 10, 255])
            } else {
                Rgba([250, 210, 20, 255])
            }
        });
        let style = auto_style(&img);
        assert_eq!(style.mode, GlyphMode::Dark);
        assert!(style.ink.luma() < 0.2);
    }

    #[test]
    fn yellow_bolt_on_black_stays_bright() {
        let img = RgbaImage::from_fn(200, 200, |x, y| {
            if x.abs_diff(y) < 15 {
                Rgba([255, 214, 0, 255])
            } else {
                Rgba([8, 8, 8, 255])
            }
        });
        assert_eq!(auto_style(&img).mode, GlyphMode::Bright);
    }
}
