use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// One decoded icon: 32x32 RGBA pixels.
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[repr(C)]
struct ShFileInfoW {
    h_icon: *mut c_void,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: *mut c_void,
    hbm_color: *mut c_void,
}

#[repr(C)]
struct Bitmap {
    bm_type: i32,
    bm_width: i32,
    bm_height: i32,
    bm_width_bytes: i32,
    bm_planes: u16,
    bm_bits_pixel: u16,
    bm_bits: *mut c_void,
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_LARGEICON: u32 = 0x0000_0000;
const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;
const DIB_RGB_COLORS: u32 = 0;
const BI_RGB: u32 = 0;

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        path: *const u16,
        attributes: u32,
        info: *mut ShFileInfoW,
        size: u32,
        flags: u32,
    ) -> usize;
    fn DestroyIcon(icon: *mut c_void) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetIconInfo(icon: *mut c_void, info: *mut IconInfo) -> i32;
    fn GetObjectW(handle: *mut c_void, count: i32, out: *mut c_void) -> i32;
    fn DeleteObject(handle: *mut c_void) -> i32;
    fn GetDIBits(
        dc: *mut c_void,
        bitmap: *mut c_void,
        start: u32,
        lines: u32,
        bits: *mut c_void,
        info: *mut BitmapInfo,
        usage: u32,
    ) -> i32;
    fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
    fn DeleteDC(dc: *mut c_void) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, dc: *mut c_void) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Pulls the icon bitmap out of a HICON and converts it to RGBA.
fn icon_to_rgba(hicon: *mut c_void) -> Option<Rgba> {
    unsafe {
        let mut info = IconInfo {
            f_icon: 0,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask: std::ptr::null_mut(),
            hbm_color: std::ptr::null_mut(),
        };
        if GetIconInfo(hicon, &mut info) == 0 {
            return None;
        }

        let mut bmp = Bitmap {
            bm_type: 0,
            bm_width: 0,
            bm_height: 0,
            bm_width_bytes: 0,
            bm_planes: 0,
            bm_bits_pixel: 0,
            bm_bits: std::ptr::null_mut(),
        };
        let has_color = !info.hbm_color.is_null()
            && GetObjectW(
                info.hbm_color,
                std::mem::size_of::<Bitmap>() as i32,
                &mut bmp as *mut _ as *mut c_void,
            ) != 0;

        if !has_color {
            if !info.hbm_mask.is_null() {
                DeleteObject(info.hbm_mask);
            }
            if !info.hbm_color.is_null() {
                DeleteObject(info.hbm_color);
            }
            return None;
        }

        let w = bmp.bm_width.unsigned_abs();
        let h = bmp.bm_height.unsigned_abs();
        if w == 0 || h == 0 || w > 512 || h > 512 {
            DeleteObject(info.hbm_mask);
            DeleteObject(info.hbm_color);
            return None;
        }

        let mut bi = BitmapInfo {
            header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: w as i32,
                // negative height asks for a top-down bitmap, so rows are already in order
                bi_height: -(h as i32),
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            colors: [0],
        };

        let mut buf = vec![0u8; (w * h * 4) as usize];
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);

        let lines = GetDIBits(
            dc,
            info.hbm_color,
            0,
            h,
            buf.as_mut_ptr() as *mut c_void,
            &mut bi,
            DIB_RGB_COLORS,
        );

        // mask is only needed when the icon has no alpha channel
        let mut mask_bits: Option<Vec<u8>> = None;
        if !info.hbm_mask.is_null() {
            let mut mbuf = vec![0u8; (w * h * 4) as usize];
            let mut mbi = BitmapInfo {
                header: BitmapInfoHeader {
                    bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    bi_width: w as i32,
                    bi_height: -(h as i32),
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: BI_RGB,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                colors: [0],
            };
            if GetDIBits(
                dc,
                info.hbm_mask,
                0,
                h,
                mbuf.as_mut_ptr() as *mut c_void,
                &mut mbi,
                DIB_RGB_COLORS,
            ) > 0
            {
                mask_bits = Some(mbuf);
            }
        }

        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        if !info.hbm_mask.is_null() {
            DeleteObject(info.hbm_mask);
        }
        DeleteObject(info.hbm_color);

        if lines == 0 {
            return None;
        }

        // BGRA -> RGBA, filling alpha from the mask when the icon is opaque
        let some_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
        let mut out = vec![0u8; (w * h * 4) as usize];
        for (i, px) in buf.chunks_exact(4).enumerate() {
            let b = px[0];
            let g = px[1];
            let r = px[2];
            let mut a = px[3];
            if !some_alpha {
                a = match &mask_bits {
                    Some(m) => {
                        // mask: white = transparent
                        let mpx = &m[i * 4..i * 4 + 4];
                        if mpx[0] != 0 || mpx[1] != 0 || mpx[2] != 0 {
                            0
                        } else {
                            255
                        }
                    }
                    None => 255,
                };
            }
            out[i * 4] = r;
            out[i * 4 + 1] = g;
            out[i * 4 + 2] = b;
            out[i * 4 + 3] = a;
        }

        Some(Rgba {
            width: w,
            height: h,
            pixels: out,
        })
    }
}

/// Reads the icon of any file (exe, lnk, dll) as RGBA pixels.
pub fn load_icon(path: &Path) -> Option<Rgba> {
    if !path.exists() {
        return None;
    }
    let wpath = wide(&path.to_string_lossy());
    unsafe {
        let mut sfi = ShFileInfoW {
            h_icon: std::ptr::null_mut(),
            i_icon: 0,
            dw_attributes: 0,
            sz_display_name: [0; 260],
            sz_type_name: [0; 80],
        };
        let ok = SHGetFileInfoW(
            wpath.as_ptr(),
            0,
            &mut sfi,
            std::mem::size_of::<ShFileInfoW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok == 0 || sfi.h_icon.is_null() {
            return None;
        }
        let rgba = icon_to_rgba(sfi.h_icon);
        DestroyIcon(sfi.h_icon);
        rgba
    }
}

/// Icon for a path that may not exist (uses the file-type default).
pub fn load_icon_any(path: &Path) -> Option<Rgba> {
    if let Some(icon) = load_icon(path) {
        return Some(icon);
    }
    let is_exe = path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !is_exe {
        return None;
    }
    let wpath = wide(&path.to_string_lossy());
    unsafe {
        let mut sfi = ShFileInfoW {
            h_icon: std::ptr::null_mut(),
            i_icon: 0,
            dw_attributes: 0,
            sz_display_name: [0; 260],
            sz_type_name: [0; 80],
        };
        let ok = SHGetFileInfoW(
            wpath.as_ptr(),
            0,
            &mut sfi,
            std::mem::size_of::<ShFileInfoW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
        );
        if ok == 0 || sfi.h_icon.is_null() {
            return None;
        }
        let rgba = icon_to_rgba(sfi.h_icon);
        DestroyIcon(sfi.h_icon);
        rgba
    }
}

/// Turns RGBA pixels into an uncompressed-ish PNG byte vector.
pub fn encode_png(icon: &Rgba) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, icon.width, icon.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&icon.pixels).ok()?;
    }
    Some(out)
}

/// Cache directory for extracted icons.
fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(base).join("WinCleaner").join("icons");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn hash_path(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Returns a PNG byte vec for the icon of `path`, using the on-disk cache.
pub fn icon_png(path: &Path) -> Option<Vec<u8>> {
    let key = path.to_string_lossy().to_lowercase();
    let dir = cache_dir()?;
    let file = dir.join(format!("{:016x}.png", hash_path(&key)));

    if let Ok(bytes) = std::fs::read(&file) {
        if !bytes.is_empty() {
            return Some(bytes);
        }
    }

    let icon = load_icon_any(path)?;
    let png_bytes = encode_png(&icon)?;
    let _ = std::fs::write(&file, &png_bytes);
    Some(png_bytes)
}

/// Converts a DisplayIcon value ("C:\app.exe,0" or a .ico) into a path.
pub fn display_icon_path(raw: &str) -> Option<PathBuf> {
    if raw.trim().is_empty() {
        return None;
    }
    let cleaned = raw.trim().trim_matches('"');
    // strip a trailing ",0" index
    let path_part = match cleaned.rsplit_once(',') {
        Some((p, idx)) if idx.trim().parse::<i32>().is_ok() => p,
        _ => cleaned,
    };
    let p = PathBuf::from(path_part.trim().trim_matches('"'));
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

/// Best-effort icon source for an installed program.
pub fn program_icon_path(display_icon: &str, install_location: &str, uninstall: &str) -> Option<PathBuf> {
    if let Some(p) = display_icon_path(display_icon) {
        return Some(p);
    }

    // first executable inside the install folder
    if !install_location.is_empty() {
        let dir = PathBuf::from(install_location.trim().trim_matches('"'));
        if dir.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut best: Option<(u64, PathBuf)> = None;
                for e in rd.filter_map(|x| x.ok()) {
                    let p = e.path();
                    if p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                        if best.as_ref().map(|(s, _)| size > *s).unwrap_or(true) {
                            best = Some((size, p));
                        }
                    }
                }
                if let Some((_, p)) = best {
                    return Some(p);
                }
            }
        }
    }

    // the uninstaller sometimes sits next to the main exe
    if let Some(exe) = uninstall_exe(uninstall) {
        return Some(exe);
    }
    None
}

fn uninstall_exe(raw: &str) -> Option<PathBuf> {
    let c = raw.trim();
    let candidate = if let Some(rest) = c.strip_prefix('"') {
        rest.split('"').next().unwrap_or("").to_string()
    } else if let Some(pos) = c.to_lowercase().find(".exe") {
        c[..pos + 4].to_string()
    } else {
        return None;
    };
    let p = PathBuf::from(candidate);
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

/// Encodes bytes as a data URI the webview can render directly.
pub fn to_data_uri(png_bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(png_bytes.len() / 3 * 4 + 24);
    out.push_str("data:image/png;base64,");
    for chunk in png_bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
