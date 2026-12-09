//! Windows `.ico` writer.
//!
//! The 256 px entry is stored as PNG and every smaller one as a classic
//! 32-bit DIB *with* an AND mask. Windows 11 draws PNG-compressed small
//! entries (and icons whose mask is empty) as black squares in some places,
//! such as the shortcut overlay on the desktop, so the mask is not optional.

use std::io::{self, Cursor, Write};

use image::{ImageFormat, RgbaImage, imageops::FilterType};

/// Sizes written by [`encode`], largest first.
pub const SIZES: [u32; 7] = [256, 128, 64, 48, 32, 24, 16];

/// Encodes `master` (ideally 256 px or larger) as a multi-size `.ico`.
pub fn encode(master: &RgbaImage) -> io::Result<Vec<u8>> {
    let entries: Vec<(u32, Vec<u8>)> = SIZES
        .iter()
        .map(|&size| {
            let img = image::imageops::resize(master, size, size, FilterType::Lanczos3);
            let data = if size >= 256 { png(&img)? } else { dib(&img) };
            Ok((size, data))
        })
        .collect::<io::Result<_>>()?;

    let mut out = Vec::new();
    out.write_all(&0u16.to_le_bytes())?; // reserved
    out.write_all(&1u16.to_le_bytes())?; // type: icon
    out.write_all(&(entries.len() as u16).to_le_bytes())?;
    let mut offset = 6 + 16 * entries.len() as u32;
    for (size, data) in &entries {
        let side = if *size >= 256 { 0 } else { *size as u8 }; // 0 means 256
        out.write_all(&[side, side, 0, 0])?;
        out.write_all(&1u16.to_le_bytes())?; // planes
        out.write_all(&32u16.to_le_bytes())?; // bits per pixel
        out.write_all(&(data.len() as u32).to_le_bytes())?;
        out.write_all(&offset.to_le_bytes())?;
        offset += data.len() as u32;
    }
    for (_, data) in &entries {
        out.write_all(data)?;
    }
    Ok(out)
}

fn png(img: &RgbaImage) -> io::Result<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png)
        .map_err(io::Error::other)?;
    Ok(buf.into_inner())
}

/// A bottom-up BGRA bitmap followed by a 1-bit AND mask (set = transparent).
fn dib(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let mask_stride = w.div_ceil(32) * 4;
    let mut out = Vec::with_capacity((40 + w * h * 4 + mask_stride * h) as usize);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&((h * 2) as i32).to_le_bytes()); // colour + mask
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(w * h * 4 + mask_stride * h).to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette fields

    for y in (0..h).rev() {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    for y in (0..h).rev() {
        let mut row = vec![0u8; mask_stride as usize];
        for x in 0..w {
            if img.get_pixel(x, y)[3] == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&row);
    }
    out
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn writes_every_size_and_decodes_back() {
        let master = RgbaImage::from_fn(256, 256, |x, _| {
            if x < 128 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let bytes = encode(&master).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), SIZES.len() as u16);
        let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::Ico)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.dimensions(), (256, 256));
        assert_eq!(decoded.get_pixel(10, 10), &Rgba([255, 0, 0, 255]));
        assert_eq!(decoded.get_pixel(250, 10)[3], 0);
    }

    #[test]
    fn mask_marks_transparent_pixels() {
        let img = RgbaImage::from_fn(16, 16, |x, _| {
            if x == 0 {
                Rgba([0, 0, 0, 0])
            } else {
                Rgba([9, 9, 9, 255])
            }
        });
        let d = dib(&img);
        let mask = &d[40 + 16 * 16 * 4..];
        assert_eq!(mask.len(), 4 * 16);
        assert!(mask.chunks(4).all(|row| row == [0x80, 0, 0, 0]));
    }
}
