//! The sample logos in `assets/samples` each stand for one style: the
//! analysis must keep picking it, and every icon must render cleanly.

use std::path::PathBuf;

use iconforge::{GlyphMode, auto_style, ico, render};

fn sample(name: &str) -> image::RgbaImage {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/samples")
        .join(name);
    image::open(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .to_rgba8()
}

#[test]
fn every_sample_gets_its_style() {
    let expected = [
        ("1-chat.png", GlyphMode::Light),
        ("2-play.png", GlyphMode::Light),
        ("3-gear.png", GlyphMode::Light),
        ("4-bolt.png", GlyphMode::Bright),
        ("5-note.png", GlyphMode::Dark),
        ("6-leaf.png", GlyphMode::Silhouette),
        ("7-planets.png", GlyphMode::Art),
        ("8-slime.png", GlyphMode::Art),
        ("9-sunset.png", GlyphMode::Cover),
    ];
    for (name, mode) in expected {
        assert_eq!(auto_style(&sample(name)).mode, mode, "{name}");
    }
}

#[test]
fn round_badges_drop_their_rim_and_pixel_art_stays_crisp() {
    assert!(auto_style(&sample("1-chat.png")).circle < 1.0);
    let slime = auto_style(&sample("8-slime.png"));
    assert!(slime.pixelated && slime.ground);
}

#[test]
fn two_coloured_badges_get_a_diagonal_gradient() {
    let gear = auto_style(&sample("3-gear.png"));
    assert!(gear.diagonal);
    assert_ne!(gear.top, gear.bottom);
}

#[test]
fn icons_render_with_clear_corners_and_encode_as_ico() {
    let logo = sample("1-chat.png");
    let icon = render(&logo, &auto_style(&logo), 256);
    assert_eq!(icon.get_pixel(2, 2)[3], 0, "corners stay transparent");
    assert_eq!(icon.get_pixel(128, 124)[3], 255, "the tile is opaque");
    let bytes = ico::encode(&icon).unwrap();
    let back = image::load_from_memory(&bytes).unwrap();
    assert_eq!(back.width(), 256);
}
