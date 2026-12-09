//! Windows only: the icon Explorer shows for any file (`.exe`, `.lnk`,
//! `.url`, `.dll`, folders...), at up to 256 pixels.

use anyhow::{Context, Result, bail};
use image::{Rgba, RgbaImage};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::core::HSTRING;

/// Deletes the bitmap when dropped.
struct Owned(HBITMAP);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: The bitmap was returned to us by GetImage and is ours to free.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

/// Loads the shell icon of `path` at `side` pixels.
pub fn load(path: &std::path::Path, side: u32) -> Result<RgbaImage> {
    let full =
        std::fs::canonicalize(path).with_context(|| format!("{} not found", path.display()))?;
    let text = full.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    let side = side.min(256) as i32;
    // SAFETY: COM is initialised for this thread before the shell is used;
    // the bitmap returned by GetImage is owned (and freed) by `Owned`.
    let bitmap = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(text), None)
                .with_context(|| format!("the shell cannot open {text}"))?;
        Owned(
            factory
                .GetImage(
                    SIZE { cx: side, cy: side },
                    SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
                )
                .with_context(|| format!("no icon for {text}"))?,
        )
    };
    read(&bitmap)
}

/// Reads the bitmap as straight-alpha RGBA, top row first.
fn read(bitmap: &Owned) -> Result<RgbaImage> {
    let mut desc = BITMAP::default();
    // SAFETY: `desc` is exactly the size passed in.
    let written = unsafe {
        GetObjectW(
            bitmap.0.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut desc).cast()),
        )
    };
    if written == 0 || desc.bmWidth <= 0 || desc.bmHeight <= 0 {
        bail!("the shell returned an empty bitmap");
    }
    let (w, h) = (desc.bmWidth as u32, desc.bmHeight as u32);
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: desc.bmWidth,
            biHeight: -desc.bmHeight, // negative: top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    // SAFETY: The buffer holds w * h * 4 bytes, what GetDIBits writes at 32 bpp.
    let lines = unsafe {
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            bitmap.0,
            0,
            h,
            Some(bgra.as_mut_ptr().cast()),
            &raw mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        lines
    };
    if lines == 0 {
        bail!("could not read the icon's pixels");
    }
    // Icons without an alpha channel report alpha 0 everywhere.
    let no_alpha = bgra.chunks_exact(4).all(|p| p[3] == 0);
    Ok(RgbaImage::from_fn(w, h, |x, y| {
        let i = ((y * w + x) * 4) as usize;
        let (b, g, r, a) = (
            bgra[i],
            bgra[i + 1],
            bgra[i + 2],
            if no_alpha { 255 } else { bgra[i + 3] },
        );
        // The shell hands out premultiplied pixels.
        let un = |v: u8| {
            if a == 0 {
                0
            } else {
                ((u16::from(v) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8
            }
        };
        Rgba([un(r), un(g), un(b), a])
    }))
}
