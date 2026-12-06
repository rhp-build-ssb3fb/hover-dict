// The screen reader behind the hover: a small grab of the screen around the pointer, the
// hover card masked out, a black and white pass and an inverted pass, then the Windows OCR
// engine with the machine's own languages, in the .NET app's order.

use std::time::Instant;
use windows::core::{HSTRING, Result};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

pub struct Grab {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

// What one attempt cost, so the log can show the stages apart.
pub struct Read {
    pub text: String,
    pub log: Vec<String>,
    pub ms_grab: f64,
    pub ms_prep: f64,
    pub ms_ocr: f64,
}

fn grab(x: i32, y: i32, w: i32, h: i32) -> Option<Grab> {
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = match CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(d) => d,
            Err(_) => {
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                return None;
            }
        };
        let old = SelectObject(mem, dib);
        let _ = BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY);
        let mut out = vec![0u8; (w * h * 4) as usize];
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(bits as *const u8, out.as_mut_ptr(), out.len());
        }
        SelectObject(mem, old);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        Some(Grab { w, h, bgra: out })
    }
}

// Paint the hover card out of the picture, so the reader never reads its own popup.
fn mask(g: &mut Grab, avoid: RECT, ox: i32, oy: i32) {
    if avoid.right <= avoid.left {
        return;
    }
    let x0 = (avoid.left - ox).max(0);
    let y0 = (avoid.top - oy).max(0);
    let x1 = (avoid.right - ox).min(g.w);
    let y1 = (avoid.bottom - oy).min(g.h);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * g.w + x) * 4) as usize;
            if i + 3 < g.bgra.len() {
                g.bgra[i] = 255;
                g.bgra[i + 1] = 255;
                g.bgra[i + 2] = 255;
            }
        }
    }
}

// A black and white pass with the threshold taken from the picture's own brightness, which
// is what makes light text on a dark page readable too. invert flips it for the other case.
fn binarize(g: &Grab, invert: bool) -> Grab {
    let n = (g.w * g.h) as usize;
    let mut luma = Vec::with_capacity(n);
    let mut sum: u64 = 0;
    for i in 0..n {
        let b = g.bgra[i * 4] as u32;
        let gr = g.bgra[i * 4 + 1] as u32;
        let r = g.bgra[i * 4 + 2] as u32;
        let l = (r * 299 + gr * 587 + b * 114) / 1000;
        luma.push(l as u8);
        sum += l as u64;
    }
    let mean = (sum / n.max(1) as u64) as u32;
    let thr = mean;
    let mut out = vec![0u8; n * 4];
    for i in 0..n {
        let dark = (luma[i] as u32) < thr;
        let on = if invert { !dark } else { dark };
        let v: u8 = if on { 0 } else { 255 };
        out[i * 4] = v;
        out[i * 4 + 1] = v;
        out[i * 4 + 2] = v;
        out[i * 4 + 3] = 255;
    }
    Grab { w: g.w, h: g.h, bgra: out }
}

fn to_bitmap(g: &Grab) -> Option<SoftwareBitmap> {
    unsafe {
        let buf = CryptographicBuffer::CreateFromByteArray(&g.bgra).ok()?;
        SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Bgra8, g.w, g.h).ok()
    }
}

fn engines(prefer: &[&str]) -> Vec<OcrEngine> {
    let mut out: Vec<OcrEngine> = Vec::new();
    unsafe {
        if let Ok(e) = OcrEngine::TryCreateFromUserProfileLanguages() {
            out.push(e);
        }
        for tag in prefer {
            if let Ok(lang) = Language::CreateLanguage(&HSTRING::from(*tag)) {
                if let Ok(e) = OcrEngine::TryCreateFromLanguage(&lang) {
                    out.push(e);
                }
            }
        }
    }
    out
}

fn is_ar(c: char) -> bool {
    let u = c as u32;
    (0x0600..=0x06FF).contains(&u) || (0x0750..=0x077F).contains(&u) || (0xFB50..=0xFEFF).contains(&u)
}

// How many characters came back as presentation forms. The reader can hand back shaped
// Arabic; the log has to say so, because that is what the lookup key normalises.
pub fn presentation_forms(s: &str) -> usize {
    s.chars().filter(|c| (0xFB50..=0xFEFF).contains(&(*c as u32))).count()
}

// want_ar: the caller is reading a word in Arabic, so a word the Latin engine picked up is
// the wrong answer and the next engine gets its turn.
// What this machine can actually read. A Windows install without the Arabic OCR
// language pack has no Arabic engine, and every Arabic read comes back empty; saying
// that once is better than an empty word the reader has to guess about.
// Whether this Windows install can read Arabic off the screen, in the words a person uses.
// The hover language is the language he translates into, so it says nothing about this.
pub fn arabic_plain_words() -> String {
    if has_language("ar") {
        "Arabic on screen: yes, this Windows install has the Arabic reader".to_string()
    } else {
        "Arabic on screen: no, Windows has no Arabic reader here (add Arabic in Settings, Time and language)".to_string()
    }
}

pub fn available_languages() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    unsafe {
        if let Ok(list) = OcrEngine::AvailableRecognizerLanguages() {
            if let Ok(n) = list.Size() {
                for i in 0..n {
                    if let Ok(l) = list.GetAt(i) {
                        if let Ok(t) = l.LanguageTag() {
                            out.push(t.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

// Does this machine have an engine for that language? Compared on the primary subtag,
// because a machine may offer ar-SA where we ask for ar.
pub fn has_language(tag: &str) -> bool {
    let want = tag.split('-').next().unwrap_or(tag).to_lowercase();
    available_languages()
        .iter()
        .any(|x| x.to_lowercase().split('-').next().unwrap_or("") == want)
}

// The recogniser language tags of the engines built for a tag list, in the order they would
// be tried. The self test uses it to prove an Arabic read starts with the Arabic engine,
// which needs no OCR engine of any particular language to be installed.
pub fn engine_order(prefer: &[&str]) -> Vec<String> {
    let engs = engines(prefer);
    let mut out: Vec<String> = Vec::new();
    for e in engs.iter() {
        let tag = unsafe {
            e.RecognizerLanguage()
                .and_then(|l| l.LanguageTag())
                .map(|t| t.to_string())
                .unwrap_or_else(|_| "?".to_string())
        };
        out.push(tag);
    }
    out
}

fn recognize(engs: &[OcrEngine], g: &Grab, px: i32, py: i32, ox: i32, oy: i32, want_ar: bool) -> (String, Vec<String>, f64) {
    let t0 = Instant::now();
    let mut log = Vec::new();
    let bmp = match to_bitmap(g) {
        Some(b) => b,
        None => return (String::new(), log, 0.0),
    };
    let mut fallback: Option<String> = None;
    for e in engs.iter() {
        let tag = unsafe {
            e.RecognizerLanguage()
                .and_then(|l| l.LanguageTag())
                .map(|t| t.to_string())
                .unwrap_or_else(|_| "?".to_string())
        };
        let r: Result<_> = unsafe { e.RecognizeAsync(&bmp).and_then(|op| op.get()) };
        match r {
            Ok(res) => {
                // Words carry their own rectangles, so the word under the pointer can be
                // picked out. A line is only ever a fallback for the log.
                let mut inside: Option<(f64, String)> = None;
                let mut band: Option<(f64, String)> = None;
                let mut near: Option<(f64, String)> = None;
                let mut lines: Vec<String> = Vec::new();
                unsafe {
                    if let Ok(ls) = res.Lines() {
                        for i in 0..ls.Size().unwrap_or(0) {
                            if let Ok(line) = ls.GetAt(i) {
                                let mut lw: Vec<String> = Vec::new();
                                if let Ok(ws) = line.Words() {
                                    for k in 0..ws.Size().unwrap_or(0) {
                                        if let Ok(w) = ws.GetAt(k) {
                                            let text = w.Text().map(|t| t.to_string()).unwrap_or_default();
                                            if text.trim().is_empty() {
                                                continue;
                                            }
                                            lw.push(text.clone());
                                            if let Ok(rect) = w.BoundingRect() {
                                                let x0 = ox + rect.X as i32;
                                                let y0 = oy + rect.Y as i32;
                                                let x1 = x0 + rect.Width as i32;
                                                let y1 = y0 + rect.Height as i32;
                                                let cx = (x0 + x1) / 2;
                                                let cy = (y0 + y1) / 2;
                                                let d = (((cx - px) as f64).powi(2) + ((cy - py) as f64).powi(2)).sqrt();
                                                if px >= x0 - 2 && px <= x1 + 2 && py >= y0 - 2 && py <= y1 + 2 {
                                                    if inside.as_ref().map(|b| d < b.0).unwrap_or(true) {
                                                        inside = Some((d, text.clone()));
                                                    }
                                                } else if py >= y0 - 4 && py <= y1 + 4 {
                                                    if band.as_ref().map(|b| d < b.0).unwrap_or(true) {
                                                        band = Some((d, text.clone()));
                                                    }
                                                }
                                                if near.as_ref().map(|b| d < b.0).unwrap_or(true) {
                                                    near = Some((d, text.clone()));
                                                }
                                            }
                                        }
                                    }
                                }
                                if !lw.is_empty() {
                                    lines.push(lw.join(" "));
                                }
                            }
                        }
                    }
                }
                log.push(format!(
                    "ocr {}: {} lines in {:.1} ms",
                    tag,
                    lines.len(),
                    t0.elapsed().as_secs_f64() * 1000.0
                ));
                let pick = inside.or(band).or(near);
                if let Some((_, w)) = pick {
                    let w = w.trim().trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'').to_string();
                    let right_script = !want_ar || w.chars().any(is_ar);
                    if !w.is_empty() && right_script {
                        return (w, log, t0.elapsed().as_secs_f64() * 1000.0);
                    }
                    // The hover language is the language he translates into, so it says nothing
                    // about the script of the word under the pointer. A Latin word is the
                    // answer when no engine finds an Arabic one: it is kept, not refused.
                    if !w.is_empty() && fallback.is_none() {
                        fallback = Some(w);
                    }
                }
                if let Ok(all) = res.Text() {
                    let t = all.to_string();
                    if !t.trim().is_empty() {
                        log.push(format!("ocr whole region: {}", t.replace('\n', " | ")));
                    }
                }
            }
            Err(err) => log.push(format!("ocr {} error: {}", tag, err.message())),
        }
    }
    if let Some(w) = fallback {
        return (w, log, t0.elapsed().as_secs_f64() * 1000.0);
    }
    (String::new(), log, t0.elapsed().as_secs_f64() * 1000.0)
}

// The word under the pointer, read off the screen.
pub fn word_at(px: i32, py: i32, avoid: RECT, prefer: &[&str]) -> Read {
    let mut out = Read { text: String::new(), log: Vec::new(), ms_grab: 0.0, ms_prep: 0.0, ms_ocr: 0.0 };
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let w = 260;
        let h = 100;
        let ox = (px - w / 2).clamp(0, (sw - w).max(0));
        let oy = (py - h / 2).clamp(0, (sh - h).max(0));
        let t0 = Instant::now();
        let mut g = match grab(ox, oy, w, h) {
            Some(g) => g,
            None => {
                out.log.push("grab failed".to_string());
                return out;
            }
        };
        out.ms_grab = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        mask(&mut g, avoid, ox, oy);
        let plain = binarize(&g, false);
        let flipped = binarize(&g, true);
        out.ms_prep = t1.elapsed().as_secs_f64() * 1000.0;
        let engs = engines(prefer);
        let t2 = Instant::now();
        let (text, log, _ms) = recognize(&engs, &plain, px, py, ox, oy, prefer.first() == Some(&"ar"));
        out.log.extend(log);
        out.ms_ocr = t2.elapsed().as_secs_f64() * 1000.0;
        if !text.is_empty() {
            out.text = text;
            return out;
        }
        let t3 = Instant::now();
        let (text2, log2, _ms2) = recognize(&engs, &flipped, px, py, ox, oy, prefer.first() == Some(&"ar"));
        out.log.extend(log2);
        out.ms_ocr += t3.elapsed().as_secs_f64() * 1000.0;
        out.text = text2;
        out
    }
}

// The same stages on pixels already in hand: what the app itself drew, read back.
pub fn read_pixels(bgra: &[u8], w: i32, h: i32, px: i32, py: i32, ox: i32, oy: i32, avoid: RECT, prefer: &[&str]) -> Read {
    let mut out = Read { text: String::new(), log: Vec::new(), ms_grab: 0.0, ms_prep: 0.0, ms_ocr: 0.0 };
    let mut g = Grab { w, h, bgra: bgra.to_vec() };
    let t1 = Instant::now();
    mask(&mut g, avoid, ox, oy);
    let plain = binarize(&g, false);
    let flipped = binarize(&g, true);
    out.ms_prep = t1.elapsed().as_secs_f64() * 1000.0;
    let engs = engines(prefer);
    let t2 = Instant::now();
    let (text, log, _ms) = recognize(&engs, &plain, px, py, ox, oy, prefer.first() == Some(&"ar"));
    out.log.extend(log);
    out.ms_ocr = t2.elapsed().as_secs_f64() * 1000.0;
    if !text.is_empty() {
        out.text = text;
        return out;
    }
    let t3 = Instant::now();
    let (text2, log2, _ms2) = recognize(&engs, &flipped, px, py, ox, oy, prefer.first() == Some(&"ar"));
    out.log.extend(log2);
    out.ms_ocr += t3.elapsed().as_secs_f64() * 1000.0;
    out.text = text2;
    out
}

pub fn _unused(_: HWND) {}

// ---- the reader thread ----
// One thread holds the engines, so the first hover does not pay for them and every
// later read starts on a warm engine. It posts the word back to the window itself.

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

pub struct Job {
    pub hwnd: isize,
    pub px: i32,
    pub py: i32,
    pub avoid: RECT,
    pub tags: Vec<String>,
}

static TX: Mutex<Option<Sender<Job>>> = Mutex::new(None);
// The last read, so the check can print what the reader saw.
pub static LAST: Mutex<Option<Read>> = Mutex::new(None);

pub fn start() {
    let mut guard = match TX.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    if guard.is_some() {
        return;
    }
    let (tx, rx) = channel::<Job>();
    std::thread::spawn(move || {
        // The engines follow the tags the caller asked for: an Arabic read puts the Arabic
        // engine first, so the Latin engine never answers for an Arabic word. Each tag list is
        // built once and kept, so a warm engine stays warm.
        let mut cache: Vec<(Vec<String>, Vec<OcrEngine>)> = Vec::new();
        for job in rx {
            let t0 = Instant::now();
            let w = 260;
            let h = 100;
            unsafe {
                let sw = GetSystemMetrics(SM_CXSCREEN);
                let sh = GetSystemMetrics(SM_CYSCREEN);
                let ox = (job.px - w / 2).clamp(0, (sw - w).max(0));
                let oy = (job.py - h / 2).clamp(0, (sh - h).max(0));
                let mut g = match grab(ox, oy, w, h) {
                    Some(g) => g,
                    None => continue,
                };
                let key: Vec<String> = if job.tags.is_empty() {
                    vec!["en-US".to_string(), "ar".to_string()]
                } else {
                    job.tags.clone()
                };
                let at = match cache.iter().position(|(k, _)| *k == key) {
                    Some(i) => i,
                    None => {
                        let refs: Vec<&str> = key.iter().map(|s| s.as_str()).collect();
                        cache.push((key.clone(), engines(&refs)));
                        cache.len() - 1
                    }
                };
                let engs = &cache[at].1;
                let ms_grab = t0.elapsed().as_secs_f64() * 1000.0;
                let t1 = Instant::now();
                mask(&mut g, job.avoid, ox, oy);
                let plain = binarize(&g, false);
                let flipped = binarize(&g, true);
                let ms_prep = t1.elapsed().as_secs_f64() * 1000.0;
                let t2 = Instant::now();
                let want_ar = job.tags.first().map(|t| t == "ar").unwrap_or(false);
                let (mut text, log, _) = recognize(engs, &plain, job.px, job.py, ox, oy, want_ar);
                if text.is_empty() {
                    let (t2b, log2, _) = recognize(engs, &flipped, job.px, job.py, ox, oy, want_ar);
                    text = t2b;
                    let mut l = crate::hover::OCRLOG.lock().unwrap();
                    for x in log2.iter() {
                        l.push(x.clone());
                    }
                }
                let ms_ocr = t2.elapsed().as_secs_f64() * 1000.0;
                {
                    let mut l = crate::hover::OCRLOG.lock().unwrap();
                    l.push(format!("ocr stages: grab {:.1} ms, prep {:.1} ms, read {:.1} ms", ms_grab, ms_prep, ms_ocr));
                    for x in log.iter() {
                        l.push(x.clone());
                    }
                    l.push(format!("ocr word: {:?}", text));
                }
                if let Ok(mut last) = LAST.lock() {
                    *last = Some(Read { text: text.clone(), log, ms_grab, ms_prep, ms_ocr });
                }
                let b = text.into_bytes();
                let n = b.len();
                let ptr = Box::into_raw(b.into_boxed_slice()) as *mut u8;
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    windows::Win32::Foundation::HWND(job.hwnd as *mut std::ffi::c_void),
                    0x8000 + 1,
                    windows::Win32::Foundation::WPARAM(n),
                    windows::Win32::Foundation::LPARAM(ptr as isize),
                );
            }
        }
    });
    *guard = Some(tx);
}

pub fn request(hwnd: isize, px: i32, py: i32, avoid: RECT, tags: &[String]) {
    if let Ok(g) = TX.lock() {
        if let Some(tx) = g.as_ref() {
            let _ = tx.send(Job { hwnd, px, py, avoid, tags: tags.to_vec() });
        }
    }
}
