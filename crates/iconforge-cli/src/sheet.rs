//! Contact sheet: every input next to the icon made from it.

use std::path::Path;

use anyhow::Result;
use image::{Rgba, RgbaImage, imageops};

const CELL: u32 = 160;
const PAD: u32 = 16;
const COLUMNS: u32 = 3;

/// Writes a grid of `before → after` pairs on a soft background.
pub fn write(pairs: &[(RgbaImage, RgbaImage)], path: &Path) -> Result<()> {
    let rows = (pairs.len() as u32).div_ceil(COLUMNS).max(1);
    let pair_w = CELL * 2 + PAD * 3;
    let (w, h) = (COLUMNS * pair_w + PAD, rows * (CELL + PAD * 2) + PAD);
    let mut sheet = RgbaImage::from_fn(w, h, |_, y| {
        let t = y as f32 / h as f32;
        let v = |a: f32, b: f32| (a + (b - a) * t) as u8;
        Rgba([v(246.0, 226.0), v(244.0, 228.0), v(250.0, 238.0), 255])
    });

    for (i, (before, after)) in pairs.iter().enumerate() {
        let (col, row) = (i as u32 % COLUMNS, i as u32 / COLUMNS);
        let x = PAD + col * pair_w;
        let y = PAD * 2 + row * (CELL + PAD * 2);
        let logo = fit(before, CELL - 40);
        let ox = x + (CELL - logo.width()) / 2;
        let oy = y + (CELL - logo.height()) / 2;
        imageops::overlay(&mut sheet, &logo, i64::from(ox), i64::from(oy));
        arrow(&mut sheet, x + CELL + PAD / 2, y + CELL / 2);
        let icon = imageops::resize(after, CELL, CELL, imageops::FilterType::Lanczos3);
        imageops::overlay(
            &mut sheet,
            &icon,
            i64::from(x + CELL + PAD * 2),
            i64::from(y),
        );
    }
    sheet.save(path)?;
    Ok(())
}

fn fit(img: &RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let scale = side as f32 / w.max(h) as f32;
    let (nw, nh) = (
        ((w as f32 * scale) as u32).max(1),
        ((h as f32 * scale) as u32).max(1),
    );
    let filter = if w.max(h) <= 64 {
        imageops::FilterType::Nearest
    } else {
        imageops::FilterType::Lanczos3
    };
    imageops::resize(img, nw, nh, filter)
}

/// A small grey chevron pointing right, centred at (`cx`, `cy`).
fn arrow(img: &mut RgbaImage, cx: u32, cy: u32) {
    for d in 0..8u32 {
        for t in 0..3u32 {
            for (x, y) in [(cx - 4 + d + t, cy - 8 + d), (cx - 4 + d + t, cy + 8 - d)] {
                if x < img.width() && y < img.height() {
                    img.put_pixel(x, y, Rgba([150, 150, 160, 255]));
                }
            }
        }
    }
}
