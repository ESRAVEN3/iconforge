//! Drawing the tile: squircle, gradient, shadows, gloss and the symbol.

use image::{Rgba, RgbaImage};
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, PixmapPaint, Point, PremultipliedColorU8, Rect, SpreadMode, Stroke, Transform,
};

use crate::glyph::{extract, fit};
use crate::{GlyphMode, Rgb, Style};

/// Exponent of the superellipse. macOS icons sit close to 5.
const SQUIRCLE_N: f32 = 5.0;
/// Share of the canvas taken by the tile, as in Apple's icon grid (824/1024).
const BODY: f32 = 0.805;

/// Outline of a superellipse filling the square at (`x`, `y`) of side `side`.
#[must_use]
pub fn squircle(x: f32, y: f32, side: f32) -> Path {
    let r = side / 2.0;
    let (cx, cy) = (x + r, y + r);
    let mut pb = PathBuilder::new();
    let steps = 256;
    for i in 0..steps {
        let t = std::f32::consts::TAU * i as f32 / steps as f32;
        let (s, c) = t.sin_cos();
        let px = cx + r * c.signum() * c.abs().powf(2.0 / SQUIRCLE_N);
        let py = cy + r * s.signum() * s.abs().powf(2.0 / SQUIRCLE_N);
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
    pb.finish().expect("a squircle has area")
}

fn color(c: Rgb, alpha: f32) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn gradient(p0: Point, p1: Point, stops: Vec<GradientStop>) -> Paint<'static> {
    Paint {
        shader: LinearGradient::new(p0, p1, stops, SpreadMode::Pad, Transform::identity())
            .expect("gradient stops are valid"),
        anti_alias: true,
        ..Paint::default()
    }
}

/// Converts an image into a premultiplied pixmap.
fn to_pixmap(img: &RgbaImage) -> Pixmap {
    let mut pm = Pixmap::new(img.width().max(1), img.height().max(1)).expect("non-empty image");
    for (dst, src) in pm.pixels_mut().iter_mut().zip(img.pixels()) {
        let a = u16::from(src[3]);
        let pre = |v: u8| ((u16::from(v) * a + 127) / 255) as u8;
        *dst = PremultipliedColorU8::from_rgba(pre(src[0]), pre(src[1]), pre(src[2]), src[3])
            .expect("premultiplied channels never exceed alpha");
    }
    pm
}

/// Converts a premultiplied pixmap back into a straight-alpha image.
fn to_image(pm: &Pixmap) -> RgbaImage {
    let mut img = RgbaImage::new(pm.width(), pm.height());
    for (dst, src) in img.pixels_mut().zip(pm.pixels()) {
        let c = src.demultiply();
        *dst = Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    img
}

/// Soft shadow of an alpha mask: three box blurs approach a gaussian.
fn soft_shadow(alpha: &[f32], w: usize, h: usize, radius: usize, strength: f32) -> Pixmap {
    let mut a = alpha.to_vec();
    let mut tmp = vec![0f32; a.len()];
    for _ in 0..3 {
        box_blur(&a, &mut tmp, w, h, radius, true);
        box_blur(&tmp, &mut a, w, h, radius, false);
    }
    let mut pm = Pixmap::new(w as u32, h as u32).expect("non-empty");
    for (dst, v) in pm.pixels_mut().iter_mut().zip(&a) {
        let alpha = (v * strength * 255.0).round().clamp(0.0, 255.0) as u8;
        *dst = PremultipliedColorU8::from_rgba(0, 0, 0, alpha).expect("black is always valid");
    }
    pm
}

/// One pass of a running-sum box blur, along rows or columns.
fn box_blur(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, rows: bool) {
    let (lines, len) = if rows { (h, w) } else { (w, h) };
    let at = |line: usize, i: usize| if rows { line * w + i } else { i * w + line };
    let span = (2 * r + 1) as f32;
    for line in 0..lines {
        let mut sum = 0f32;
        for i in 0..=r.min(len - 1) {
            sum += src[at(line, i)];
        }
        for i in 0..len {
            dst[at(line, i)] = sum / span;
            if i + r + 1 < len {
                sum += src[at(line, i + r + 1)];
            }
            if i >= r {
                sum -= src[at(line, i - r)];
            }
        }
    }
}

fn alpha_of(pm: &Pixmap) -> Vec<f32> {
    pm.pixels()
        .iter()
        .map(|p| f32::from(p.alpha()) / 255.0)
        .collect()
}

/// Geometry shared by the drawing steps: canvas side, tile square and clip.
struct Frame {
    s: f32,
    size: u32,
    side: f32,
    x: f32,
    y: f32,
    tile: Path,
    clip: Mask,
}

impl Frame {
    fn new(size: u32) -> Self {
        let s = size as f32;
        let side = s * BODY;
        let x = (s - side) / 2.0;
        let y = x - s * 0.016;
        let tile = squircle(x, y, side);
        let mut clip = Mask::new(size, size).expect("size is not zero");
        clip.fill_path(&tile, FillRule::Winding, true, Transform::identity());
        Self {
            s,
            size,
            side,
            x,
            y,
            tile,
            clip,
        }
    }

    fn blank(&self) -> Pixmap {
        Pixmap::new(self.size, self.size).expect("size is not zero")
    }

    /// Blurred black copy of `shape`'s alpha.
    fn shadow_of(&self, shape: &Pixmap, radius: f32, strength: f32) -> Pixmap {
        let n = self.size as usize;
        soft_shadow(&alpha_of(shape), n, n, radius.max(1.0) as usize, strength)
    }
}

/// Renders `logo` as a square icon of `size` pixels in the given style.
#[must_use]
pub fn render(logo: &RgbaImage, style: &Style, size: u32) -> RgbaImage {
    let f = Frame::new(size);
    let mut canvas = f.blank();
    draw_tile_shadow(&mut canvas, &f);
    draw_background(&mut canvas, &f, style);
    if style.mode == GlyphMode::Cover {
        draw_cover(&mut canvas, &f, logo);
    } else {
        draw_symbol(&mut canvas, &f, logo, style);
    }
    draw_finish(&mut canvas, &f);
    to_image(&canvas)
}

/// Drop shadow of the tile, slightly lower than the tile itself.
fn draw_tile_shadow(canvas: &mut Pixmap, f: &Frame) {
    let mut shape = f.blank();
    let black = Paint {
        shader: tiny_skia::Shader::SolidColor(Color::BLACK),
        anti_alias: true,
        ..Paint::default()
    };
    shape.fill_path(
        &f.tile,
        &black,
        FillRule::Winding,
        Transform::from_translate(0.0, f.s * 0.02),
        None,
    );
    let shadow = f.shadow_of(&shape, f.s * 0.016, 0.3);
    canvas.draw_pixmap(
        0,
        0,
        shadow.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// Brand gradient, plus grass when asked for.
fn draw_background(canvas: &mut Pixmap, f: &Frame, style: &Style) {
    let id = Transform::identity();
    let (p0, p1) = if style.diagonal {
        (
            Point::from_xy(f.x, f.y),
            Point::from_xy(f.x + f.side, f.y + f.side),
        )
    } else {
        (Point::from_xy(0.0, f.y), Point::from_xy(0.0, f.y + f.side))
    };
    let bg = gradient(
        p0,
        p1,
        vec![
            GradientStop::new(0.0, color(style.top, 1.0)),
            GradientStop::new(1.0, color(style.bottom, 1.0)),
        ],
    );
    canvas.fill_path(&f.tile, &bg, FillRule::Winding, id, None);

    if style.ground {
        let top = f.y + f.side * 0.72;
        let grass = gradient(
            Point::from_xy(0.0, top),
            Point::from_xy(0.0, f.y + f.side),
            vec![
                GradientStop::new(0.0, color(Rgb::new(120, 200, 80), 1.0)),
                GradientStop::new(1.0, color(Rgb::new(60, 140, 50), 1.0)),
            ],
        );
        let rect = Rect::from_xywh(f.x, top, f.side, f.side * 0.3).expect("finite rect");
        canvas.fill_rect(rect, &grass, id, Some(&f.clip));
    }
}

/// The artwork itself, slightly larger than the tile so it bleeds off.
fn draw_cover(canvas: &mut Pixmap, f: &Frame, logo: &RgbaImage) {
    let art = to_pixmap(logo);
    let z = f.side * 1.18 / art.width().max(art.height()) as f32;
    let (aw, ah) = (art.width() as f32 * z, art.height() as f32 * z);
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    let t = Transform::from_row(
        z,
        0.0,
        0.0,
        z,
        f.s / 2.0 - aw / 2.0,
        f.y + f.side / 2.0 - ah / 2.0,
    );
    canvas.draw_pixmap(0, 0, art.as_ref(), &paint, t, Some(&f.clip));
}

/// The extracted symbol, centred, over its own soft shadow.
fn draw_symbol(canvas: &mut Pixmap, f: &Frame, logo: &RgbaImage, style: &Style) {
    let id = Transform::identity();
    let plain = PixmapPaint::default();
    let symbol = extract(logo, style.mode, style.ink, style.circle, style.zone);
    let box_side = (f.side * style.glyph_size).round() as u32;
    let fitted = to_pixmap(&fit(&symbol, box_side.max(1), style.pixelated));
    let gx = ((f.s - box_side as f32) / 2.0).round() as i32;
    let mut gy = (f.y + (f.side - box_side as f32) / 2.0).round() as i32;
    if style.ground {
        gy -= (f.side * 0.04) as i32;
    }
    // Shadow under the symbol, so white symbols lift off the tile.
    let mut lifted = f.blank();
    lifted.draw_pixmap(
        gx,
        gy + (f.s * 0.012) as i32,
        fitted.as_ref(),
        &plain,
        id,
        None,
    );
    let shadow = f.shadow_of(&lifted, f.s * 0.012, 0.28);
    canvas.draw_pixmap(0, 0, shadow.as_ref(), &plain, id, Some(&f.clip));
    canvas.draw_pixmap(gx, gy, fitted.as_ref(), &plain, id, Some(&f.clip));
}

/// Gloss on the upper half, a hairline edge and a faint light rim.
fn draw_finish(canvas: &mut Pixmap, f: &Frame) {
    let id = Transform::identity();
    let gloss = gradient(
        Point::from_xy(0.0, f.y),
        Point::from_xy(0.0, f.y + f.side * 0.55),
        vec![
            GradientStop::new(0.0, color(Rgb::WHITE, 0.24)),
            GradientStop::new(1.0, color(Rgb::WHITE, 0.0)),
        ],
    );
    canvas.fill_path(&f.tile, &gloss, FillRule::Winding, id, None);

    let stroke = Stroke {
        width: (f.s / 200.0).max(1.0),
        ..Stroke::default()
    };
    let line = |c: Color| Paint {
        shader: tiny_skia::Shader::SolidColor(c),
        anti_alias: true,
        ..Paint::default()
    };
    canvas.stroke_path(&f.tile, &line(color(Rgb::BLACK, 0.18)), &stroke, id, None);
    let inset = f.s * 0.006;
    let rim = squircle(f.x + inset, f.y + inset, f.side - 2.0 * inset);
    canvas.stroke_path(
        &rim,
        &line(color(Rgb::WHITE, 0.27)),
        &stroke,
        id,
        Some(&f.clip),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squircle_is_between_a_circle_and_a_square() {
        let path = squircle(0.0, 0.0, 100.0);
        let b = path.bounds();
        assert!((b.width() - 100.0).abs() < 0.5 && (b.height() - 100.0).abs() < 0.5);
        let mut mask = Mask::new(100, 100).unwrap();
        mask.fill_path(&path, FillRule::Winding, false, Transform::identity());
        let filled = mask.data().iter().filter(|&&v| v > 0).count() as f32 / 10_000.0;
        // A circle covers 0.785 of its square; a superellipse of n=5 about 0.94.
        assert!((0.88..0.97).contains(&filled), "{filled}");
    }

    #[test]
    fn render_leaves_corners_clear_and_fills_the_centre() {
        let logo = RgbaImage::from_pixel(64, 64, Rgba([255, 255, 255, 255]));
        let style = Style {
            mode: GlyphMode::Silhouette,
            ..Style::default()
        };
        let icon = render(&logo, &style, 256);
        assert_eq!(icon.dimensions(), (256, 256));
        assert_eq!(icon.get_pixel(0, 0)[3], 0);
        assert_eq!(icon.get_pixel(128, 122)[3], 255);
    }

    #[test]
    fn box_blur_keeps_the_total() {
        let mut src = vec![0f32; 50 * 50];
        src[25 * 50 + 25] = 1.0;
        let mut dst = vec![0f32; src.len()];
        box_blur(&src, &mut dst, 50, 50, 3, true);
        let total: f32 = dst.iter().sum();
        assert!((total - 1.0).abs() < 1e-5);
    }
}
