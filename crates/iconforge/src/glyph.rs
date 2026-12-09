//! Pulling the symbol out of a logo and fitting it into a box.

use image::{Rgba, RgbaImage, imageops::FilterType};

use crate::color::{luma, saturation, smoothstep};
use crate::{GlyphMode, Rgb};

/// Which part of the source to look at, in fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Zone {
    pub const FULL: Self = Self {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
}

/// Bounding box of the pixels whose alpha is above `threshold`:
/// `(x, y, width, height)`, or `None` for an empty image.
#[must_use]
pub fn content_bounds(img: &RgbaImage, threshold: u8) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > threshold {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    (x0 != u32::MAX).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// Keeps the part of the logo that becomes the symbol, coloured for the tile.
///
/// * `circle`: when below 1, only pixels inside a circle of that fraction of
///   the logo's radius are kept (drops outer rings of round logos).
/// * `zone`: only pixels inside this part of the image are kept.
#[must_use]
pub fn extract(src: &RgbaImage, mode: GlyphMode, ink: Rgb, circle: f32, zone: Zone) -> RgbaImage {
    let (w, h) = src.dimensions();
    let bounds = content_bounds(src, 20).unwrap_or((0, 0, w, h));
    let cx = bounds.0 as f32 + bounds.2 as f32 / 2.0;
    let cy = bounds.1 as f32 + bounds.3 as f32 / 2.0;
    let radius = circle * bounds.2.max(bounds.3) as f32 / 2.0;
    // White specks on the very rim of a logo are anti-aliasing or frames,
    // never the symbol: in `Light` mode they would shrink the fitted symbol.
    let rim = (bounds.2.max(bounds.3) as f32 * 0.04).max(1.0);
    let on_rim = |x: u32, y: u32| {
        let (x, y) = (x as f32, y as f32);
        x < bounds.0 as f32 + rim
            || y < bounds.1 as f32 + rim
            || x >= (bounds.0 + bounds.2) as f32 - rim
            || y >= (bounds.1 + bounds.3) as f32 - rim
    };

    RgbaImage::from_fn(w, h, |x, y| {
        let p = src.get_pixel(x, y);
        let (r, g, b) = (p[0], p[1], p[2]);
        let mut a = f32::from(p[3]) / 255.0;
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        if fx < zone.left || fx > zone.right || fy < zone.top || fy > zone.bottom {
            a = 0.0;
        }
        if circle < 1.0 {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            a *= 1.0 - smoothstep(radius - 2.0, radius + 1.0, d);
        }
        let l = luma(r, g, b);
        let s = saturation(r, g, b);
        let (k, color) = match mode {
            GlyphMode::Light if on_rim(x, y) => (0.0, Rgb::WHITE),
            GlyphMode::Light => (
                a * smoothstep(0.55, 0.8, l) * (1.0 - smoothstep(0.2, 0.45, s)),
                Rgb::WHITE,
            ),
            GlyphMode::Dark => (a * (1.0 - smoothstep(0.22, 0.42, l)), ink),
            GlyphMode::Bright => (a * smoothstep(0.28, 0.45, l), Rgb::new(r, g, b)),
            GlyphMode::Silhouette => (smoothstep(0.35, 0.65, a), Rgb::WHITE),
            GlyphMode::Art | GlyphMode::Cover => (a, Rgb::new(r, g, b)),
        };
        Rgba([
            color.r,
            color.g,
            color.b,
            (k.clamp(0.0, 1.0) * 255.0).round() as u8,
        ])
    })
}

/// Crops to the visible content and scales it to fit a `side` square,
/// centred. `pixelated` keeps hard pixel edges (for pixel art).
#[must_use]
pub fn fit(img: &RgbaImage, side: u32, pixelated: bool) -> RgbaImage {
    let mut out = RgbaImage::new(side, side);
    let Some((x, y, w, h)) = content_bounds(img, 20) else {
        return out;
    };
    let crop = image::imageops::crop_imm(img, x, y, w, h).to_image();
    let scale = side as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale).round() as u32).clamp(1, side);
    let nh = ((h as f32 * scale).round() as u32).clamp(1, side);
    let filter = if pixelated {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    };
    let resized = image::imageops::resize(&crop, nw, nh, filter);
    image::imageops::overlay(
        &mut out,
        &resized,
        i64::from((side - nw) / 2),
        i64::from((side - nh) / 2),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white_square_on_blue() -> RgbaImage {
        RgbaImage::from_fn(100, 100, |x, y| {
            if (40..60).contains(&x) && (40..60).contains(&y) {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([40, 60, 220, 255])
            }
        })
    }

    #[test]
    fn light_mode_keeps_only_the_white_symbol() {
        let g = extract(
            &white_square_on_blue(),
            GlyphMode::Light,
            Rgb::WHITE,
            1.0,
            Zone::FULL,
        );
        assert_eq!(content_bounds(&g, 128), Some((40, 40, 20, 20)));
    }

    #[test]
    fn silhouette_keeps_the_whole_shape_in_white() {
        let g = extract(
            &white_square_on_blue(),
            GlyphMode::Silhouette,
            Rgb::WHITE,
            1.0,
            Zone::FULL,
        );
        assert_eq!(content_bounds(&g, 128), Some((0, 0, 100, 100)));
        assert_eq!(g.get_pixel(5, 5), &Rgba([255, 255, 255, 255]));
    }

    #[test]
    fn zone_and_circle_drop_the_outside() {
        let img = white_square_on_blue();
        let zone = Zone {
            left: 0.5,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        let g = extract(&img, GlyphMode::Art, Rgb::WHITE, 1.0, zone);
        assert_eq!(g.get_pixel(10, 50)[3], 0);
        let g = extract(&img, GlyphMode::Art, Rgb::WHITE, 0.5, Zone::FULL);
        assert_eq!(g.get_pixel(2, 2)[3], 0);
        assert_eq!(g.get_pixel(50, 50)[3], 255);
    }

    #[test]
    fn fit_centres_and_fills_the_box() {
        let g = extract(
            &white_square_on_blue(),
            GlyphMode::Light,
            Rgb::WHITE,
            1.0,
            Zone::FULL,
        );
        let f = fit(&g, 64, false);
        let (x, y, w, h) = content_bounds(&f, 128).unwrap();
        assert!(w >= 62 && h >= 62, "{w}x{h}");
        assert!(x <= 1 && y <= 1);
    }
}
