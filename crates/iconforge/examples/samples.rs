//! Draws the original sample logos used in the README, one per style the
//! analysis can pick. Every logo here is made up for this project.
//!
//! ```text
//! cargo run -p iconforge --example samples -- assets/samples
//! ```

use std::f32::consts::PI;
use std::path::PathBuf;

use image::{Rgba, RgbaImage, imageops};

const SIZE: u32 = 512;
const SUPERSAMPLE: u32 = 4;

/// Paints a logo from a function of normalised coordinates (-1..1, y down)
/// that returns a colour or nothing, averaging 4x4 samples per pixel.
fn paint(f: impl Fn(f32, f32) -> Option<[f32; 4]>) -> RgbaImage {
    RgbaImage::from_fn(SIZE, SIZE, |px, py| {
        let mut acc = [0f32; 4];
        for sy in 0..SUPERSAMPLE {
            for sx in 0..SUPERSAMPLE {
                let x = ((px * SUPERSAMPLE + sx) as f32 + 0.5) / (SIZE * SUPERSAMPLE) as f32 * 2.0
                    - 1.0;
                let y = ((py * SUPERSAMPLE + sy) as f32 + 0.5) / (SIZE * SUPERSAMPLE) as f32 * 2.0
                    - 1.0;
                if let Some(c) = f(x, y) {
                    for i in 0..3 {
                        acc[i] += c[i] * c[3];
                    }
                    acc[3] += c[3];
                }
            }
        }
        let n = (SUPERSAMPLE * SUPERSAMPLE) as f32;
        let a = acc[3] / n;
        if a <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let ch = |v: f32| (v / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgba([
            ch(acc[0]),
            ch(acc[1]),
            ch(acc[2]),
            (a * 255.0).round() as u8,
        ])
    })
}

fn hex(c: &str) -> [f32; 4] {
    let c: iconforge::Rgb = c.parse().expect("valid colour");
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        1.0,
    ]
}

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        1.0,
    ]
}

fn rounded_box(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> bool {
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r <= 0.0
}

fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// Point-in-polygon by ray casting.
fn polygon(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let ((xi, yi), (xj, yj)) = (pts[i], pts[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Cheap deterministic noise in -1..1.
fn noise(x: f32, y: f32) -> f32 {
    let h = ((x * 12.9898 + y * 78.233).sin() * 43_758.547).fract();
    h * 2.0 - 1.0
}

/// A chat bubble with typing dots on a round blue badge: white symbol.
fn chat() -> RgbaImage {
    paint(|x, y| {
        if !circle(x, y, 0.0, 0.0, 0.96) {
            return None;
        }
        let blue = hex("#2f6bff");
        let bubble = rounded_box(x, y + 0.06, 0.55, 0.36, 0.2)
            || polygon(x, y, &[(-0.3, 0.2), (-0.42, 0.55), (-0.05, 0.28)]);
        let dot = [-0.24, 0.0, 0.24]
            .iter()
            .any(|&cx| circle(x, y, cx, -0.06, 0.08));
        Some(if bubble && !dot { hex("#ffffff") } else { blue })
    })
}

/// A play triangle on a red rounded rectangle: white symbol.
fn play() -> RgbaImage {
    paint(|x, y| {
        if !rounded_box(x, y, 0.95, 0.66, 0.3) {
            return None;
        }
        let tri = polygon(x, y, &[(-0.22, -0.32), (-0.22, 0.32), (0.34, 0.0)]);
        Some(if tri { hex("#ffffff") } else { hex("#e82a3c") })
    })
}

/// A neon bolt on a black square: bright symbol on black.
fn bolt() -> RgbaImage {
    paint(|x, y| {
        let pts = [
            (0.12, -0.8),
            (-0.42, 0.1),
            (-0.04, 0.1),
            (-0.16, 0.8),
            (0.42, -0.14),
            (0.04, -0.14),
            (0.2, -0.8),
        ];
        Some(if polygon(x, y, &pts) {
            hex("#ffd400")
        } else {
            hex("#0a0a0a")
        })
    })
}

/// A flat green leaf with a stem: one colour, becomes a silhouette.
fn leaf() -> RgbaImage {
    paint(|x, y| {
        // Rotate 45° so the leaf leans.
        let (c, s) = ((PI / 4.0).cos(), (PI / 4.0).sin());
        let (u, v) = (x * c - y * s, x * s + y * c);
        let lens = circle(u, v, 0.0, -0.55, 0.95) && circle(u, v, 0.0, 0.55, 0.95);
        let vein = u.abs() < 0.03 && v.abs() < 0.6;
        let stem = u.abs() < 0.04 && (0.35..0.95).contains(&v);
        (lens && !vein || stem).then(|| hex("#2fb35a"))
    })
}

/// Lines of dark text on a yellow note: dark symbol on a bright colour.
fn note() -> RgbaImage {
    paint(|x, y| {
        if !rounded_box(x, y, 0.82, 0.92, 0.18) {
            return None;
        }
        let lines = [(-0.4, 0.55), (-0.05, 0.55), (0.3, 0.32)]
            .iter()
            .any(|&(cy, hw)| rounded_box(x + (0.55 - hw), y - cy, hw, 0.09, 0.09));
        Some(if lines {
            hex("#1a1a1a")
        } else {
            hex("#ffd23f")
        })
    })
}

/// A 16x16 slime sprite blown up 16x: pixel art.
fn slime() -> RgbaImage {
    const ART: [&str; 16] = [
        "................",
        "................",
        "......####......",
        "....##gggg##....",
        "...#gggggwwg#...",
        "..#ggggggwwgg#..",
        "..#gggggggggg#..",
        ".#gggggggggggg#.",
        ".#ggkkggggkkgg#.",
        ".#ggkkggggkkgg#.",
        ".#gggggggggggg#.",
        ".#ggggdddddggg#.",
        ".#dgggggggggdd#.",
        "..#dddddddddd#..",
        "...##########...",
        "................",
    ];
    let small = RgbaImage::from_fn(16, 16, |x, y| {
        match ART[y as usize].as_bytes()[x as usize] {
            b'#' => Rgba([30, 60, 40, 255]),
            b'g' => Rgba([90, 200, 110, 255]),
            b'd' => Rgba([50, 140, 80, 255]),
            b'w' => Rgba([230, 255, 230, 255]),
            b'k' => Rgba([20, 30, 25, 255]),
            _ => Rgba([0, 0, 0, 0]),
        }
    });
    imageops::resize(&small, 256, 256, imageops::FilterType::Nearest)
}

/// A painted sunset over mountains, edge to edge: covers the tile.
fn sunset() -> RgbaImage {
    paint(|x, y| {
        let t = f32::midpoint(y, 1.0);
        let mut c = mix(hex("#3b1e6e"), hex("#ff8a3d"), t * 1.3);
        if circle(x, y, 0.15, 0.05, 0.32) {
            c = mix(hex("#fff1b0"), hex("#ffb347"), (y + 0.27) / 0.64);
        }
        let far = y > 0.35 + 0.18 * (x * 3.1).sin() + 0.08 * (x * 7.3).cos();
        let near = y > 0.58 + 0.12 * (x * 2.2 + 1.0).sin();
        if far {
            c = mix(hex("#6b3f8f"), hex("#3a2160"), (y - 0.3) * 1.5);
        }
        if near {
            c = mix(hex("#2a1640"), hex("#120a20"), (y - 0.5) * 2.0);
        }
        let n = noise(x, y) * 0.03;
        Some([c[0] + n, c[1] + n, c[2] + n, 1.0])
    })
}

/// Three shaded planets in different colours: detailed art, kept as is.
fn planets() -> RgbaImage {
    let light = (-0.5f32, -0.6f32, 0.62f32);
    let shade = |x: f32, y: f32, cx: f32, cy: f32, r: f32, base: &str| {
        let (dx, dy) = ((x - cx) / r, (y - cy) / r);
        let dz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
        let lambert = (dx * light.0 + dy * light.1 + dz * light.2).max(0.0);
        mix(
            mix(hex(base), hex("#000000"), 0.55),
            hex(base),
            0.25 + lambert,
        )
    };
    paint(move |x, y| {
        if circle(x, y, 0.38, 0.4, 0.42) {
            return Some(shade(x, y, 0.38, 0.4, 0.42, "#3fa9f5"));
        }
        if circle(x, y, -0.3, -0.2, 0.55) {
            let mut c = shade(x, y, -0.3, -0.2, 0.55, "#f26b3a");
            if ((y + 0.2) * 9.0).sin() > 0.6 {
                c = mix(c, hex("#ffd7a8"), 0.35);
            }
            return Some(c);
        }
        circle(x, y, 0.55, -0.55, 0.22).then(|| shade(x, y, 0.55, -0.55, 0.22, "#8c6bff"))
    })
}

/// A white gear on a purple-to-orange badge: white symbol, two brand colours.
fn gear() -> RgbaImage {
    paint(|x, y| {
        if !rounded_box(x, y, 0.92, 0.92, 0.42) {
            return None;
        }
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let teeth = 0.5
            + 0.1
                * (if (a * 8.0 / (2.0 * PI)).rem_euclid(1.0) < 0.5 {
                    1.0
                } else {
                    0.0
                });
        let gear = r < teeth && r > 0.2;
        let t = (x + y + 2.0) / 4.0;
        Some(if gear {
            hex("#ffffff")
        } else {
            mix(hex("#7b2ff7"), hex("#ff8a00"), t)
        })
    })
}

type Draw = fn() -> RgbaImage;

fn main() -> image::ImageResult<()> {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "assets/samples".into()),
    );
    std::fs::create_dir_all(&out)?;
    let samples: [(&str, Draw); 9] = [
        ("chat", chat),
        ("play", play),
        ("gear", gear),
        ("bolt", bolt),
        ("note", note),
        ("leaf", leaf),
        ("planets", planets),
        ("slime", slime),
        ("sunset", sunset),
    ];
    for (i, (name, draw)) in samples.iter().enumerate() {
        let path = out.join(format!("{}-{name}.png", i + 1));
        draw().save(&path)?;
        println!("{}", path.display());
    }
    Ok(())
}
