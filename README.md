<div align="center">

# iconforge

**Turn any logo into a macOS Big Sur style app icon, automatically.**

[![CI](https://github.com/ESRAVEN3/iconforge/actions/workflows/ci.yml/badge.svg)](https://github.com/ESRAVEN3/iconforge/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Rust 2024](https://img.shields.io/badge/rust-2024_edition-orange.svg)

[Leer en español](README.es.md)

![Logos on the left, the icons iconforge made from them on the right](assets/showcase.png)

</div>

iconforge looks at a logo, works out what kind of logo it is and redesigns it
as a squircle tile in the brand colour, with the symbol on top, a soft shadow
and a glassy gloss. No settings are needed: the nine icons above were all made
by one command with every option left at its default.

On Windows it also reads the icon of any program or shortcut directly, so you
can point it at a `.exe` or `.lnk` and get a matching `.ico` back.

## Why

I wanted my Windows desktop to match a macOS style dock, so I redesigned every
desktop icon by hand: pick the brand colour, cut out the symbol, paint it white,
fix the odd ones. iconforge is that process written down as code, so the
computer makes those decisions itself.

## Features

- **Automatic style detection.** Each logo is measured (brand hue, how much
  of it is white, black, coloured or shaded, whether it is round, whether it is
  pixel art) and one of six styles is picked, with a reason you can print with
  `--explain`.
- **Brand colours.** The dominant hue becomes the tile's gradient. Logos with
  two strong hues get a diagonal gradient between them.
- **Faithful details.** Outer rings of round badges are dropped, pixel art
  keeps hard edges, specks on a logo's rim are ignored.
- **Proper `.ico` files** with every size from 16 to 256 px, written so that
  Windows 11 never draws them as black squares (see [below](#the-ico-detail)).
- **Reads Windows apps**: `.exe`, `.lnk`, `.url`, `.dll` through the shell's
  own icon loader.
- **Contact sheets** (`--sheet`) to compare before and after at a glance.
- Every choice can be **overridden**: mode, colours, symbol size, crop.

## Install

```sh
cargo install --git https://github.com/ESRAVEN3/iconforge iconforge-cli
```

Or download `iconforge.exe` from the [releases](https://github.com/ESRAVEN3/iconforge/releases).

## Usage

```sh
# Every image in a folder, PNG and ICO side by side in ./icons
iconforge logos/

# A Windows program or shortcut
iconforge "C:\Windows\System32\notepad.exe" "%USERPROFILE%\Desktop\Steam.lnk"

# See what was detected and why
iconforge logo.png --explain

# Take over: white symbol on your own colours, larger
iconforge logo.png --mode light --colors "#ff3d8b,#6b57ff" --diagonal --glyph-size 0.7

# Compare everything in one image
iconforge logos/ --sheet before-after.png
```

| Option | What it does |
|---|---|
| `-o, --out <DIR>` | Where to write the icons (default `icons`) |
| `-f, --format png\|ico\|both` | What to write (default both) |
| `-s, --size <PX>` | Side of the PNG (default 1024) |
| `-m, --mode <MODE>` | `light`, `dark`, `bright`, `silhouette`, `art` or `cover` |
| `-c, --colors <TOP[,BOTTOM]>` | Tile gradient |
| `--diagonal` | Gradient from corner to corner |
| `--glyph-size <0.2-1>` | Symbol size as a share of the tile |
| `--circle <0.1-1>` | Keep only a circle of the logo (drops rings) |
| `--zone <l,t,r,b>` | Keep only part of the logo |
| `--ink <COLOR>` | Symbol colour in `dark` mode |
| `--pixelated`, `--ground` | Hard pixel edges; a strip of grass |
| `--sheet <FILE>` | Write a before/after contact sheet |
| `-e, --explain` | Print the measurements behind each choice |

## How it works

### 1. Measuring the logo

Inside the logo's bounding box, every opaque pixel is classified:

| Measure | Meaning |
|---|---|
| coverage | share of the box that is opaque (a circle covers about π/4) |
| white, black, coloured | share of near white, near black (not navy or purple) and saturated pixels |
| main hue | share of coloured pixels within 10° of the strongest hue window |
| tone spread | brightness deviation of the coloured pixels: flat logo or shaded one |
| colours | distinct colours at 5 bits per channel |
| block size | GCD of every run of identical pixels: above 1 only for blown-up pixel art |

The brand colour is the average of the pixels around the strongest hue; a
second colour is kept when another hue, at least 40° away, is strong enough.

### 2. Choosing a style

The rules are checked in order and the first one that fits wins:

| Style | When | Example |
|---|---|---|
| `cover` | edge to edge and very rich (a painting, a game's key art) | sunset |
| `art` + pixels | tiny, or blown up with hard edges | slime |
| `bright` | coloured symbol on real black | bolt |
| `light` | white symbol on a coloured or dark badge | chat, play, gear |
| `dark` | dark symbol on a bright colour | note |
| `silhouette` | one flat colour | leaf |
| `art` | anything else, kept as is on a soft tint | planets |

### 3. Drawing the icon

Drawn with [tiny-skia](https://github.com/RazrFalcon/tiny-skia):

- the tile is a **superellipse** (|x|⁵ + |y|⁵ = 1), the shape of macOS icons,
  taking 80.5 % of the canvas as in Apple's 824/1024 grid;
- shadows are three passes of a **box blur**, which approach a Gaussian at a
  fraction of the cost;
- the symbol is cropped to its content, scaled into the tile (Lanczos3, or
  nearest neighbour for pixel art) and lifted by its own soft shadow;
- a white gloss fades over the upper half, with a hairline edge outside and a
  light rim inside.

### The `.ico` detail

The 256 px image is stored as PNG and every smaller one as a classic 32-bit
bitmap **with its AND mask filled in**. Windows 11 draws small PNG entries,
and icons whose mask is empty, as black squares in some places, such as the
desktop's shortcut overlay. I found that the hard way while building this.

## As a library

```rust
let logo = image::open("logo.png")?.to_rgba8();
let style = iconforge::auto_style(&logo); // or build a `Style` yourself
let icon = iconforge::render(&logo, &style, 1024);
icon.save("icon.png")?;
std::fs::write("icon.ico", iconforge::ico::encode(&icon)?)?;
```

## Development

```sh
cargo test                     # unit tests and the sample regression test
cargo clippy --all-targets     # pedantic lints are on for the workspace
cargo run -p iconforge --example samples -- assets/samples   # redraw the samples
cargo run -p iconforge-cli --release -- assets/samples --sheet assets/showcase.png -f png
```

The sample logos in `assets/samples` are drawn by code in
[`examples/samples.rs`](crates/iconforge/examples/samples.rs), one per style,
and the test suite checks that each one keeps getting its style.

## License

[MIT](LICENSE)
