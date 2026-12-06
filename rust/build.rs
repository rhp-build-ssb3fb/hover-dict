// The exe's own icon.
//
// It is drawn here instead of being checked in as a binary, so the repository stays text and
// the picture is described in code. A small multi-size .ico is written, then handed to the
// Windows resource compiler, which puts it inside the exe: that is the icon Explorer, the
// taskbar, Alt+Tab and the title bar read. On a non-Windows host nothing is compiled in.

use std::fs;
use std::path::PathBuf;

// 16 first: that is the size the title bar and the taskbar use, so it is the one that has to
// stay readable. The rest are for the larger views in Explorer.
const SIZES: [u32; 5] = [16, 24, 32, 48, 64];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    let ico = out.join("hoverdict.ico");
    if let Err(e) = fs::write(&ico, make_ico()) {
        panic!("the icon could not be written: {e}");
    }
    let host = std::env::var("HOST").unwrap_or_default();
    if !host.contains("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_string_lossy().as_ref());
    if let Err(e) = res.compile() {
        panic!("the icon could not be put into the exe: {e}");
    }
}

fn make_ico() -> Vec<u8> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for s in SIZES {
        images.push((s, dib(s)));
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (s, data) in images.iter() {
        let b = if *s >= 256 { 0u8 } else { *s as u8 };
        out.push(b);
        out.push(b);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in images.iter() {
        out.extend_from_slice(data);
    }
    out
}

// One icon image in the uncompressed form Windows has always read: a bitmap header, the
// pixels bottom-up in BGRA, then the one-bit mask (all zero, because the alpha says it all).
fn dib(s: u32) -> Vec<u8> {
    let px = tile(s);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(s as i32).to_le_bytes());
    out.extend_from_slice(&((s * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&((s * s * 4) as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..s).rev() {
        for x in 0..s {
            let i = ((y * s + x) * 4) as usize;
            out.extend_from_slice(&px[i..i + 4]);
        }
    }
    let mask_row = ((s + 31) / 32 * 4) as usize;
    out.extend(std::iter::repeat(0u8).take(mask_row * s as usize));
    out
}

// A dark rounded tile with an amber H. No text, no thin detail: at 16 px the two stems and
// the crossbar still come out as an H.
fn tile(s: u32) -> Vec<u8> {
    let mut px = vec![0u8; (s * s * 4) as usize];
    let f = s as f32;
    let r = f * 0.20;
    // BGRA
    let bg = [0x33u8, 0x26, 0x1f, 0xff];
    let fg = [0x57u8, 0xc8, 0xff, 0xff];
    for y in 0..s {
        for x in 0..s {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if !inside_round(fx, fy, f, r) {
                continue;
            }
            let c = if is_h(fx, fy, f) { fg } else { bg };
            let i = ((y * s + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    px
}

fn inside_round(x: f32, y: f32, s: f32, r: f32) -> bool {
    let cx = x.clamp(r, s - r);
    let cy = y.clamp(r, s - r);
    let (dx, dy) = (x - cx, y - cy);
    dx * dx + dy * dy <= r * r + 0.01
}

fn is_h(x: f32, y: f32, s: f32) -> bool {
    let bar = y >= 0.22 * s && y <= 0.78 * s;
    let left = x >= 0.26 * s && x <= 0.39 * s;
    let right = x >= 0.61 * s && x <= 0.74 * s;
    let cross = y >= 0.45 * s && y <= 0.55 * s && x >= 0.26 * s && x <= 0.74 * s;
    (bar && (left || right)) || cross
}
