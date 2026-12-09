//! `iconforge`: turn logos, images and (on Windows) apps into macOS style icons.

mod sheet;
#[cfg(windows)]
mod shell;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use iconforge::{GlyphMode, Rgb, Style, Zone};
use image::RgbaImage;

/// Turn any logo into a macOS Big Sur style app icon.
///
/// The style is picked by looking at each logo: the brand colour becomes the
/// tile, and the symbol is drawn in white, in ink, in colour or as it is.
/// Every choice can be overridden with the options below.
#[derive(Parser, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent command line switch"
)]
#[command(version, about, long_about = None)]
struct Cli {
    /// Images (png, jpg, ico, bmp, webp) or folders of them. On Windows also
    /// any file Explorer shows an icon for: .exe, .lnk, .url, .dll...
    #[arg(required = true)]
    inputs: Vec<PathBuf>,

    /// Folder for the icons.
    #[arg(short, long, default_value = "icons")]
    out: PathBuf,

    /// What to write for each input.
    #[arg(short, long, value_enum, default_value_t = Format::Both)]
    format: Format,

    /// Side of the PNG in pixels (the ICO always holds 16 to 256).
    #[arg(short, long, default_value_t = 1024)]
    size: u32,

    /// How to take the symbol; detected per logo when left out.
    #[arg(short, long, value_parser = parse_mode)]
    mode: Option<GlyphMode>,

    /// Tile colours, top and bottom: `#5865f2` or `#7983ff,#4450d6`.
    #[arg(short, long, value_parser = parse_colors)]
    colors: Option<(Rgb, Rgb)>,

    /// Run the gradient from the top-left corner to the bottom-right one.
    #[arg(long)]
    diagonal: bool,

    /// Symbol size as a share of the tile (0.2 to 1).
    #[arg(long)]
    glyph_size: Option<f32>,

    /// Keep only a circle of this share of the logo (drops outer rings).
    #[arg(long)]
    circle: Option<f32>,

    /// Keep only part of the logo: `left,top,right,bottom` as shares (0 to 1).
    #[arg(long, value_parser = parse_zone)]
    zone: Option<Zone>,

    /// Colour of the symbol in `dark` mode.
    #[arg(long)]
    ink: Option<Rgb>,

    /// Scale with hard pixel edges (pixel art).
    #[arg(long)]
    pixelated: bool,

    /// Draw grass at the bottom of the tile.
    #[arg(long)]
    ground: bool,

    /// Also write a contact sheet of every input next to its icon.
    #[arg(long)]
    sheet: Option<PathBuf>,

    /// Print what was detected in each logo and why its style was chosen.
    #[arg(short, long)]
    explain: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Format {
    Png,
    Ico,
    Both,
}

fn parse_mode(s: &str) -> Result<GlyphMode, String> {
    s.parse()
}

fn parse_colors(s: &str) -> Result<(Rgb, Rgb), String> {
    let mut parts = s.split(',');
    let top: Rgb = parts
        .next()
        .unwrap_or_default()
        .parse()
        .map_err(|e| format!("{e}"))?;
    let bottom = match parts.next() {
        Some(p) => p.parse().map_err(|e| format!("{e}"))?,
        None => top.shift_lightness(-0.2),
    };
    if parts.next().is_some() {
        return Err("give one or two colours".into());
    }
    Ok((top, bottom))
}

fn parse_zone(s: &str) -> Result<Zone, String> {
    let v: Vec<f32> = s
        .split(',')
        .map(|p| p.trim().parse::<f32>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    match v[..] {
        [left, top, right, bottom] if left < right && top < bottom => Ok(Zone {
            left,
            top,
            right,
            bottom,
        }),
        _ => Err("expected left,top,right,bottom with left < right and top < bottom".into()),
    }
}

const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "ico", "bmp", "webp", "gif"];
const SHELL_EXTENSIONS: [&str; 5] = ["exe", "lnk", "url", "dll", "msc"];

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Expands folders into the files inside them that can be loaded.
fn expand(inputs: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for input in inputs {
        if input.is_dir() {
            let mut found: Vec<PathBuf> = std::fs::read_dir(input)
                .with_context(|| format!("cannot read {}", input.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    let ext = extension(p);
                    IMAGE_EXTENSIONS.contains(&ext.as_str())
                        || (cfg!(windows) && SHELL_EXTENSIONS.contains(&ext.as_str()))
                })
                .collect();
            found.sort();
            files.extend(found);
        } else {
            files.push(input.clone());
        }
    }
    if files.is_empty() {
        bail!("no images found in the given inputs");
    }
    Ok(files)
}

fn load(path: &Path) -> Result<RgbaImage> {
    let ext = extension(path);
    if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(image::open(path)
            .with_context(|| format!("cannot open {}", path.display()))?
            .to_rgba8());
    }
    #[cfg(windows)]
    {
        shell::load(path, 256)
    }
    #[cfg(not(windows))]
    {
        bail!(
            "{} is not an image (apps can only be read on Windows)",
            path.display()
        )
    }
}

impl Cli {
    /// The detected style with the command line overrides applied.
    fn style_for(&self, logo: &RgbaImage) -> (Style, String) {
        let analysis = iconforge::analyze(logo);
        let (mut style, reason) = analysis.style();
        let mut why = reason.to_owned();
        if let Some(mode) = self.mode {
            if mode != style.mode {
                // A forced mode starts from that mode's defaults, keeping the colours.
                style = Style {
                    mode,
                    top: style.top,
                    bottom: style.bottom,
                    ..Style::default()
                };
                if mode == GlyphMode::Art {
                    style.glyph_size = 0.66;
                }
            }
            why = format!("mode `{}` forced", mode.name());
        }
        if let Some((top, bottom)) = self.colors {
            style.top = top;
            style.bottom = bottom;
        }
        style.diagonal |= self.diagonal;
        style.pixelated |= self.pixelated;
        style.ground |= self.ground;
        if let Some(v) = self.glyph_size {
            style.glyph_size = v.clamp(0.2, 1.0);
        }
        if let Some(v) = self.circle {
            style.circle = v.clamp(0.1, 1.0);
        }
        if let Some(z) = self.zone {
            style.zone = z;
        }
        if let Some(ink) = self.ink {
            style.ink = ink;
        }
        if self.explain {
            why = format!(
                "{why}\n    coverage {:.2}, white {:.2}, black {:.2}, coloured {:.2}, main hue {:.2}, tone spread {:.2}, {} colours{}{}",
                analysis.coverage,
                analysis.light,
                analysis.dark,
                analysis.colored,
                analysis.hue_share,
                analysis.tone_spread,
                analysis.palette,
                analysis
                    .brand
                    .map(|b| format!(", brand {b}"))
                    .unwrap_or_default(),
                if analysis.round { ", round" } else { "" },
            );
        }
        (style, why)
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if cli.size < 16 {
        bail!("--size must be at least 16");
    }
    std::fs::create_dir_all(&cli.out)
        .with_context(|| format!("cannot create {}", cli.out.display()))?;

    let mut pairs = Vec::new();
    for path in expand(&cli.inputs)? {
        let logo = match load(&path) {
            Ok(logo) => logo,
            Err(e) => {
                eprintln!("skip {}: {e:#}", path.display());
                continue;
            }
        };
        let (style, why) = cli.style_for(&logo);
        let stem = path
            .file_stem()
            .map_or_else(|| "icon".into(), |s| s.to_string_lossy().into_owned());
        let master = iconforge::render(&logo, &style, cli.size.max(256));

        if cli.format != Format::Ico {
            let png = if cli.size == master.width() {
                master.clone()
            } else {
                image::imageops::resize(
                    &master,
                    cli.size,
                    cli.size,
                    image::imageops::FilterType::Lanczos3,
                )
            };
            png.save(cli.out.join(format!("{stem}.png")))?;
        }
        if cli.format != Format::Png {
            std::fs::write(
                cli.out.join(format!("{stem}.ico")),
                iconforge::ico::encode(&master)?,
            )?;
        }
        println!("{stem}: {} ({why})", style.mode.name());
        pairs.push((logo, master));
    }

    if let Some(path) = &cli.sheet {
        sheet::write(&pairs, path)?;
        println!("sheet: {}", path.display());
    }
    Ok(())
}
