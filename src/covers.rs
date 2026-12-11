//! Cover pictures: decoded once with GDI+, scaled to the tile and cropped to fill it, kept as plain GDI bitmaps.
//! Only the tiles near the screen stay in memory.
use crate::scan;
use std::collections::HashMap;
use windows_sys::Win32::Graphics::{Gdi::*, GdiPlus::*};

/// Bitmaps kept beyond the visible ones before the rest are dropped.
const KEEP: usize = 48;

pub struct Covers {
    cache: HashMap<(String, i32, i32), HBITMAP>,
    failed: std::collections::HashSet<String>,
}

impl Covers {
    pub fn new() -> Covers {
        let input = GdiplusStartupInput { GdiplusVersion: 1, ..unsafe { std::mem::zeroed() } };
        let mut token = 0usize;
        // the token is never passed to GdiplusShutdown: GDI+ lives as long as the process
        unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
        Covers { cache: HashMap::new(), failed: Default::default() }
    }

    /// The picture at `path` as a `w`×`h` bitmap (loaded on first use); None when it cannot be read.
    pub fn get(&mut self, path: &str, w: i32, h: i32) -> Option<HBITMAP> {
        if self.failed.contains(path) {
            return None;
        }
        let key = (path.to_owned(), w, h);
        if let Some(&b) = self.cache.get(&key) {
            return Some(b);
        }
        match load(path, w, h) {
            Some(b) => {
                self.cache.insert(key, b);
                Some(b)
            }
            None => {
                self.failed.insert(path.to_owned());
                None
            }
        }
    }

    /// Drops bitmaps not among `used` once the cache grows past what a few screens need.
    pub fn trim(&mut self, used: &[(String, i32, i32)]) {
        if self.cache.len() <= used.len() + KEEP {
            return;
        }
        self.cache.retain(|k, b| {
            let keep = used.contains(k);
            if !keep {
                unsafe { DeleteObject(*b) };
            }
            keep
        });
    }
}

fn load(path: &str, w: i32, h: i32) -> Option<HBITMAP> {
    unsafe {
        let mut img: *mut GpBitmap = std::ptr::null_mut();
        if GdipCreateBitmapFromFile(scan::w(path).as_ptr(), &mut img) != 0 || img.is_null() {
            return None;
        }
        let img = img.cast::<GpImage>();
        let (mut iw, mut ih) = (0u32, 0u32);
        GdipGetImageWidth(img, &mut iw);
        GdipGetImageHeight(img, &mut ih);
        let mut out = None;
        if iw > 0 && ih > 0 {
            // crop the source to the tile's shape, centred, so the picture fills the tile without stretching
            let (iw, ih) = (iw as i64, ih as i64);
            let (sw, sh) = if iw * h as i64 > ih * w as i64 { (ih * w as i64 / h as i64, ih) } else { (iw, iw * h as i64 / w as i64) };
            let (sx, sy) = ((iw - sw) / 2, (ih - sh) / 2);
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if !bmp.is_null() {
                let old = SelectObject(dc, bmp);
                let mut g: *mut GpGraphics = std::ptr::null_mut();
                if GdipCreateFromHDC(dc, &mut g) == 0 {
                    GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                    GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
                    let ok = GdipDrawImageRectRectI(
                        g,
                        img,
                        0,
                        0,
                        w,
                        h,
                        sx as i32,
                        sy as i32,
                        sw as i32,
                        sh as i32,
                        UnitPixel,
                        std::ptr::null(),
                        0,
                        std::ptr::null_mut(),
                    ) == 0;
                    GdipDeleteGraphics(g);
                    if ok {
                        out = Some(bmp);
                    }
                }
                SelectObject(dc, old);
                if out.is_none() {
                    DeleteObject(bmp);
                }
            }
            DeleteDC(dc);
        }
        GdipDisposeImage(img);
        out
    }
}
