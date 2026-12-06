#![cfg_attr(windows, windows_subsystem = "windows")]
// HoverDict in Rust: one small exe, a prebuilt index on disk, instant search.
// One file, like the .NET build: every part is a module in here.

mod model {
// Entry model and the text rules the dictionary page depends on.
// The behaviour is a port of the .NET HoverDict parser so the printed page
// comes out the same shape: headword, phonetic and part of speech on one line,
// numbered senses as running text, the Arabic of each sense on its own
// right-to-left line, examples in italic, sources last.

pub const AR_SEP: &str = "\u{060C} ";

#[derive(Clone, Default, Debug)]
pub struct Sense {
    pub pos: String,
    pub text: String,
    pub ar: Vec<String>,
    pub example: String,
}

#[derive(Clone, Default, Debug)]
pub struct Entry {
    pub head: String,
    pub phonetic: String,
    pub head_ar: String,
    pub senses: Vec<Sense>,
    pub sources: Vec<String>,
}

impl Entry {
    pub fn add_sense(&mut self, s: Sense) {
        if !s.text.is_empty() {
            for x in self.senses.iter_mut() {
                if !same_def(&x.text, &s.text) {
                    continue;
                }
                if s.text.len() > x.text.len() {
                    x.text = s.text.clone();
                }
                merge_ar(&mut x.ar, &s.ar);
                if x.example.is_empty() {
                    x.example = s.example.clone();
                }
                if x.pos.is_empty() {
                    x.pos = s.pos.clone();
                }
                return;
            }
        }
        self.senses.push(s);
    }

    pub fn add_source(&mut self, src: &str) {
        let src = src.trim();
        if src.is_empty() {
            return;
        }
        if !self.sources.iter().any(|x| x == src) {
            self.sources.push(src.to_string());
        }
    }
}

pub fn is_arabic_char(c: char) -> bool {
    let u = c as u32;
    (0x0600..=0x06FF).contains(&u) || (0x0750..=0x077F).contains(&u) || (0xFB50..=0xFEFF).contains(&u)
}

pub fn is_arabic(s: &str) -> bool {
    s.chars().any(is_arabic_char)
}

// Which way a line reads: a line that is mostly Arabic is laid out right to left,
// a line that is mostly English keeps its brackets and stops left to right even
// when an Arabic word sits inside it. Chosen per line, never per character.
pub fn mostly_arabic(s: &str) -> bool {
    let mut ar = 0i32;
    let mut lat = 0i32;
    for c in s.chars() {
        if is_arabic_char(c) {
            ar += 1;
        } else if c.is_ascii_alphabetic() {
            lat += 1;
        }
    }
    ar > lat
}

// The same word however a source voweled or accented it: Arabic harakat, the
// tatweel and Latin combining marks all go before anything is compared.
pub fn key_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let u = c as u32;
        if (0x0300..=0x036F).contains(&u) || (0x064B..=0x065F).contains(&u) {
            continue;
        }
        if u == 0x0670 || u == 0x0640 || (0x06D6..=0x06ED).contains(&u) {
            continue;
        }
        out.push(c);
    }
    out
}

pub fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in key_text(s.trim()).chars() {
        for l in c.to_lowercase() {
            out.push(l);
        }
    }
    out
}

fn def_key(s: &str) -> String {
    let k = key_text(s).to_lowercase();
    let mut out = String::with_capacity(k.len());
    let mut gap = false;
    for c in k.chars() {
        if c.is_alphanumeric() || c == '\'' || c == '-' {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else if c == ' ' {
            gap = true;
        }
    }
    out.trim().to_string()
}

pub fn same_def(a: &str, b: &str) -> bool {
    let ka = def_key(a);
    let kb = def_key(b);
    if ka.is_empty() || kb.is_empty() {
        return false;
    }
    if ka == kb {
        return true;
    }
    let (short, long) = if ka.len() <= kb.len() { (&ka, &kb) } else { (&kb, &ka) };
    if short.len() < 12 || long.len() > short.len() * 3 {
        return false;
    }
    if !long.starts_with(short.as_str()) {
        return false;
    }
    let rest = &long[short.len()..];
    rest.starts_with(' ') || rest.starts_with(';') || rest.starts_with(',')
}

// A translation is never printed twice on the same line, however a source voweled it.
pub fn merge_ar(into: &mut Vec<String>, more: &[String]) {
    let mut all: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut take = |raw: &str, all: &mut Vec<String>, seen: &mut Vec<String>| {
        for piece in raw.split(['\u{060C}', ',', ';', '\u{061B}']) {
            let t = piece.trim().trim_matches(|c: char| {
                matches!(c, '(' | ')' | '[' | ']' | ':' | '.' | '\u{200f}' | '\u{200e}')
            });
            let t = t.trim();
            if t.is_empty() {
                continue;
            }
            let k = key_text(t);
            if k.is_empty() || seen.iter().any(|x| x == &k) {
                continue;
            }
            seen.push(k);
            all.push(t.to_string());
        }
    };
    for a in into.iter() {
        take(a, &mut all, &mut seen);
    }
    for a in more.iter() {
        take(a, &mut all, &mut seen);
    }
    into.clear();
    if !all.is_empty() {
        into.push(all.join(AR_SEP));
    }
}

fn html_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut j = i + 1;
            let mut ent = String::new();
            while j < chars.len() && chars[j] != ';' && j - i < 10 {
                ent.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' {
                let rep = match ent.as_str() {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    "nbsp" => Some(" ".to_string()),
                    _ => {
                        if let Some(num) = ent.strip_prefix('#') {
                            let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                                u32::from_str_radix(hex, 16).ok()
                            } else {
                                num.parse::<u32>().ok()
                            };
                            code.and_then(char::from_u32).map(|c| c.to_string())
                        } else {
                            None
                        }
                    }
                };
                if let Some(r) = rep {
                    out.push_str(&r);
                    i = j + 1;
                    continue;
                }
            }
            out.push('&');
            i += 1;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

// Markup out, one line per block: the entry text arrives as HTML from an MDX file.
pub fn plain_html(t: &str) -> String {
    let chars: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            let mut j = i + 1;
            let mut name = String::new();
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '/' || chars[j] == '!') {
                name.push(chars[j]);
                j += 1;
            }
            while j < chars.len() && chars[j] != '>' {
                j += 1;
            }
            if j < chars.len() {
                j += 1;
            }
            let n = name.to_lowercase();
            if n == "br" || n == "/div" || n == "/p" || n == "/li" || n == "/tr" || n == "/ol" || n == "/ul" || n == "/h1" || n == "/h2" || n == "/table" {
                out.push('\n');
            }
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    html_decode(&out).trim().to_string()
}

pub fn clean_head(head: &str) -> String {
    if !head.contains('[') && !head.contains(']') {
        return head.to_string();
    }
    let cleaned = head.replace('[', "").replace(']', "");
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        head.to_string()
    } else {
        cleaned
    }
}

pub fn first_pos(text: &str) -> String {
    for raw in text.split('\n') {
        let ln = raw.trim();
        if ln.len() > 2 && ln.starts_with('[') {
            if let Some(c) = ln.find(']') {
                if c > 1 {
                    return ln[1..c].to_string();
                }
            }
        }
    }
    String::new()
}

pub fn first_phonetic(text: &str) -> String {
    for raw in text.split('\n') {
        let ln = raw.trim();
        if ln.len() > 2 && ln.starts_with('/') {
            if let Some(c) = ln[1..].find('/') {
                return ln[..c + 2].to_string();
            }
        }
        if ln.to_lowercase().starts_with("pronunciation") {
            if let Some(a) = ln.find('/') {
                if let Some(b) = ln[a + 1..].find('/') {
                    return ln[a..a + b + 2].to_string();
                }
            }
        }
        if looks_phonetic(ln) {
            return ln.trim_matches(|c: char| c == '/' || c == '[' || c == ']').to_string();
        }
    }
    String::new()
}

// A line that is a pronunciation and nothing else: it carries at least one IPA-only
// letter and no words. Such a line is never a sense.
pub fn looks_phonetic(line: &str) -> bool {
    let t = line.trim().trim_matches(|c: char| c == '/' || c == '[' || c == ']');
    if t.is_empty() || t.len() > 40 || t.split_whitespace().count() > 1 {
        return false;
    }
    let ipa = "\u{02C8}\u{02CC}\u{02D0}\u{0251}\u{0259}\u{026A}\u{028A}\u{028C}\u{0254}\u{025B}\u{00E6}\u{0252}\u{0283}\u{0292}\u{03B8}\u{00F0}\u{014B}\u{0261}\u{0279}\u{027E}\u{03C7}\u{0265}\u{0294}\u{02A4}\u{02A7}\u{025C}\u{0268}\u{0289}\u{026F}\u{0250}\u{0264}";
    if !t.chars().any(|c| ipa.contains(c)) {
        return false;
    }
    t.chars().all(|c| c.is_alphabetic() || ipa.contains(c) || c == '\'' || c == '-' || c == '.' || c == ',')
}

const POS_WORDS: &[&str] = &[
    "n", "v", "adj", "adv", "prep", "pron", "conj", "interj", "int", "num", "art", "part", "aux", "abbr",
    "noun", "verb", "adjective", "adverb", "preposition", "pronoun", "conjunction", "interjection", "phrase",
    "idiom", "prefix", "suffix", "symbol", "plural", "singular", "vt", "vi", "pl", "pp",
];

// A line that is only a part of speech tags the senses after it; it is not a sense.
pub fn pos_only(line: &str) -> Option<String> {
    let t = line.trim().trim_matches(|c: char| c == '[' || c == ']' || c == '(' || c == ')' || c == ':');
    let l = t.to_lowercase();
    let l = l.split(['.', ',', ';']).next().unwrap_or("").trim();
    if l.is_empty() || l.len() > 14 || l.split_whitespace().count() > 2 {
        return None;
    }
    if POS_WORDS.contains(&l) {
        return Some(t.to_string());
    }
    None
}

fn script(c: char) -> u8 {
    let u = c as u32;
    if (0x0600..=0x06FF).contains(&u) || (0x0750..=0x077F).contains(&u) || (0xFB50..=0xFEFF).contains(&u) {
        return 1;
    }
    if c.is_ascii_alphabetic() || (0x00C0..=0x024F).contains(&u) || (0x0370..=0x03FF).contains(&u) {
        return 2;
    }
    0
}

fn clean_part(t: &str) -> String {
    t.replace('\u{200f}', "").replace('\u{200e}', "").trim().to_string()
}

// A line split into runs of one script each: (text, is_arabic).
pub fn runs(line: &str) -> Vec<(String, bool)> {
    let mut res: Vec<(String, bool)> = Vec::new();
    let mut cur_text = String::new();
    let mut cur: u8 = 0;
    for ch in line.chars() {
        let sc = script(ch);
        if sc != 0 {
            if cur == 0 {
                cur = sc;
            } else if sc != cur {
                // A bracket or space at the boundary belongs with the run that follows it,
                // so "(Egyptian)" stays whole. A closing bracket stays with the text it closes.
                let mut cut = cur_text.len();
                while cut > 0 {
                    let tc = cur_text[..cut].chars().last().unwrap();
                    if tc.is_whitespace() || matches!(tc, '(' | '[' | '{' | '"' | '\u{201C}' | '\'') {
                        cut -= tc.len_utf8();
                    } else {
                        break;
                    }
                }
                let carry = cur_text[cut..].to_string();
                let head = cur_text[..cut].to_string();
                cur_text.clear();
                let head = head.trim().to_string();
                if !head.is_empty() {
                    res.push((head, cur == 1));
                }
                cur_text.push_str(&carry);
                cur = sc;
            }
        }
        cur_text.push(ch);
    }
    let t = cur_text.trim().to_string();
    if !t.is_empty() {
        res.push((t, cur == 1));
    }
    res
}

// One source's entry text into numbered senses. Arabic with no English gloss is not
// a sense of its own: it belongs to the sense that follows, otherwise the numbered
// list starts at 2 with a bare Arabic line above it.
pub fn parse_senses(text: &str, src: &str, head: &str) -> (Vec<Sense>, Vec<String>) {
    let mut list: Vec<Sense> = Vec::new();
    let mut leftover: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut pos = first_pos(text);
    let mut cur_example = String::new();
    let head_key = norm(head);
    for raw in text.split('\n') {
        let mut ln = raw.trim().to_string();
        if ln.is_empty() {
            continue;
        }
        // The headword often repeats at the top of the body; it is not a sense.
        if !head_key.is_empty() && norm(&ln) == head_key {
            continue;
        }
        if looks_phonetic(&ln) {
            continue;
        }
        if let Some(p) = pos_only(&ln) {
            pos = p;
            continue;
        }
        let lower = ln.to_lowercase();
        if lower.starts_with("usage examples") || lower.starts_with("pronunciation") {
            continue;
        }
        if ln.starts_with('"') || ln.starts_with("- ") {
            if cur_example.is_empty() {
                cur_example = ln.trim_matches(|c: char| c == '"' || c == ' ' || c == '-' || c == '\u{201C}' || c == '\u{201D}').to_string();
                if let Some(last) = list.last_mut() {
                    if last.example.is_empty() {
                        last.example = cur_example.clone();
                    }
                }
            }
            continue;
        }
        if ln.starts_with('=') {
            continue;
        }
        let mut tag = pos.clone();
        if ln.starts_with('[') {
            if let Some(c) = ln.find(']') {
                tag = ln[1..c].trim().to_string();
                ln = ln[c + 1..].trim().to_string();
                if ln.is_empty() {
                    continue;
                }
            }
        }
        let mut english = String::new();
        let mut arabic: Vec<String> = Vec::new();
        for (t, is_ar) in runs(&ln) {
            if is_ar {
                arabic.push(clean_part(&t));
            } else if english.is_empty() {
                english = clean_part(&t);
            }
        }
        let english = english
            .trim()
            .trim_end_matches(|c: char| matches!(c, ':' | ';' | ',' | '\u{060C}'))
            .trim()
            .to_string();
        let mut ar: Vec<String> = Vec::new();
        for a in arabic.iter() {
            let t = a
                .trim()
                .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '\u{060C}' | ';' | ',' | ':' | '.'))
                .trim();
            if !t.is_empty() && !ar.iter().any(|x| x == t) {
                ar.push(t.to_string());
            }
        }
        if english.is_empty() && ar.is_empty() {
            continue;
        }
        if english.is_empty() {
            pending.extend(ar);
            continue;
        }
        let mut same: Option<usize> = None;
        for (i, x) in list.iter().enumerate() {
            if same_def(&x.text, &english) {
                same = Some(i);
                break;
            }
        }
        if let Some(i) = same {
            if english.len() > list[i].text.len() {
                list[i].text = english;
            }
            let more = ar.clone();
            merge_ar(&mut list[i].ar, &more);
            if list[i].example.is_empty() && !cur_example.is_empty() {
                list[i].example = cur_example.clone();
            }
            continue;
        }
        let mut s = Sense { pos: tag, text: english, ar: Vec::new(), example: String::new() };
        let mut more = pending.clone();
        more.extend(ar);
        merge_ar(&mut s.ar, &more);
        pending.clear();
        list.push(s);
    }
    if !pending.is_empty() {
        if let Some(last) = list.last_mut() {
            merge_ar(&mut last.ar, &pending);
        } else {
            leftover.extend(pending);
        }
    }
    let _ = src;
    (list, leftover)
}
}

mod mdx {
// MDict (.mdx) reader. Ported from the .NET version, including the path that
// matters for the purchased bilingual files: Encrypted="2" only means the
// high bit is set on the key-block index, so the index is rebuilt by walking
// the blocks and nothing has to be registered or unlocked.

use crate::model::{clean_head, plain_html, Entry};
use std::collections::HashMap;

pub struct Mdx {
    pub title: String,
    pub items: Vec<(String, String)>, // (headword, plain text body)
}

fn be(b: &[u8], off: usize, n: usize) -> u64 {
    let mut v: u64 = 0;
    for i in 0..n {
        v = (v << 8) | b[off + i] as u64;
    }
    v
}

fn hdr_attr(hdr: &str, k: &str) -> String {
    let pat = format!("{}=\"", k);
    if let Some(i) = hdr.find(&pat) {
        let rest = &hdr[i + pat.len()..];
        if let Some(j) = rest.find('"') {
            return rest[..j].to_string();
        }
    }
    String::new()
}

fn inflate(b: &[u8], off: usize, len: usize) -> Vec<u8> {
    if off >= b.len() || len == 0 {
        return Vec::new();
    }
    let end = (off + len).min(b.len());
    let slice = &b[off..end];
    if let Ok(v) = miniz_oxide::inflate::decompress_to_vec_zlib(slice) {
        return v;
    }
    if slice.len() > 2 {
        if let Ok(v) = miniz_oxide::inflate::decompress_to_vec(&slice[2..]) {
            return v;
        }
    }
    Vec::new()
}

fn block(b: &[u8], off: usize, comp: usize, _decomp: usize) -> Option<Vec<u8>> {
    if comp < 8 || off + comp > b.len() {
        return None;
    }
    let typ = b[off] as u32 | ((b[off + 1] as u32) << 8);
    let o = off + 8;
    let n = comp - 8;
    match typ {
        0 => Some(b[o..o + n].to_vec()),
        2 => Some(inflate(b, o, n)),
        _ => None,
    }
}

fn adler32(d: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for x in d {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn first_stream(b: &[u8], from: usize, to: usize) -> Option<usize> {
    let to = to.min(b.len());
    let mut i = from;
    while i + 10 < to {
        if b[i] == 2 && b[i + 1] == 0 && b[i + 2] == 0 && b[i + 3] == 0 {
            let s = i + 8;
            if s + 1 < b.len() && b[s] == 0x78 && matches!(b[s + 1], 0x01 | 0x9c | 0xda) {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn block_end(b: &[u8], stream_start: usize, limit: usize, data: &[u8]) -> Option<usize> {
    let ad = adler32(data);
    let (b0, b1, b2, b3) = ((ad >> 24) as u8, (ad >> 16) as u8, (ad >> 8) as u8, ad as u8);
    let limit = limit.min(b.len());
    let mut i = stream_start;
    while i + 4 <= limit {
        if b[i] == b0 && b[i + 1] == b1 && b[i + 2] == b2 && b[i + 3] == b3 {
            return Some(i + 4);
        }
        i += 1;
    }
    None
}

fn decode_str(data: &[u8], off: usize, len: usize, u16enc: bool) -> String {
    let end = (off + len).min(data.len());
    if off >= end {
        return String::new();
    }
    if u16enc {
        let mut v: Vec<u16> = Vec::with_capacity(len / 2);
        let mut i = off;
        while i + 1 < end {
            v.push(u16::from_le_bytes([data[i], data[i + 1]]));
            i += 2;
        }
        String::from_utf16_lossy(&v)
    } else {
        String::from_utf8_lossy(&data[off..end]).to_string()
    }
}

fn parse_keys(data: &[u8], keys: &mut Vec<(u64, String)>, u16enc: bool, nw: usize, tw: usize) {
    let mut pos = 0usize;
    while pos + nw < data.len() {
        let id = be(data, pos, nw);
        pos += nw;
        let mut e = pos;
        if u16enc {
            while e + 1 < data.len() && !(data[e] == 0 && data[e + 1] == 0) {
                e += 2;
            }
        } else {
            while e < data.len() && data[e] != 0 {
                e += 1;
            }
        }
        keys.push((id, decode_str(data, pos, e.saturating_sub(pos), u16enc)));
        pos = e + tw;
    }
}

fn walk(
    b: &[u8],
    p: usize,
    nblocks: usize,
    nentries: usize,
    u16enc: bool,
    keys: &mut Vec<(u64, String)>,
    rec: &mut Vec<u8>,
) -> Result<(), String> {
    let nw = 8usize;
    let tw = if u16enc { 2 } else { 1 };
    let start = first_stream(b, p, p + 8192).ok_or("the key blocks could not be located")?;
    // The record header starts with the record block count and then the entry count,
    // which is the one number in this file we already know, so it is a safe place
    // to cut the key blocks off.
    let mut rp = 0usize;
    let mut i = start;
    while i + 48 < b.len() {
        let n = be(b, i, 8);
        if n > 0 && n <= 100000 && be(b, i + 8, 8) == nentries as u64 {
            rp = i;
            break;
        }
        i += 1;
    }
    if rp == 0 {
        return Err("the record blocks could not be located".into());
    }
    let mut cur = start;
    for _ in 0..nblocks {
        if cur + 8 >= rp {
            break;
        }
        let data = inflate(b, cur + 8, rp - cur - 8);
        if data.is_empty() {
            return Err("a key block did not decompress".into());
        }
        let end = block_end(b, cur + 8, rp, &data).ok_or("a key block has no end")?;
        parse_keys(&data, keys, u16enc, nw, tw);
        cur = end;
    }
    if nentries > 0 && keys.len() != nentries {
        return Err(format!("read {} of {} headwords", keys.len(), nentries));
    }
    let nrb = be(b, rp, 8) as usize;
    let pairs = rp + 32;
    let mut rc = pairs + 16 * nrb;
    if nrb == 0 || rc > b.len() {
        return Err("the record blocks could not be located".into());
    }
    for i in 0..nrb {
        let comp = be(b, pairs + i * 16, 8) as usize;
        if comp <= 8 || rc + comp > b.len() {
            return Err("a record block runs past the end of the file".into());
        }
        let d = inflate(b, rc + 8, comp - 8);
        rec.extend_from_slice(&d);
        rc += comp;
    }
    Ok(())
}

pub fn read_file(path: &str) -> Result<Mdx, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {}", path, e))?;
    if b.len() < 16 {
        return Err("file too short".into());
    }
    let hl = be(&b, 0, 4) as usize;
    if hl == 0 || 4 + hl + 4 > b.len() {
        return Err("bad header".into());
    }
    let hdr = decode_str(&b, 4, hl, true);
    let mut p = 4 + hl + 4;
    let ver: f64 = hdr_attr(&hdr, "GeneratedByEngineVersion").parse().unwrap_or(1.2);
    let v2 = ver >= 2.0;
    let encs = hdr_attr(&hdr, "Encoding").to_uppercase();
    let encr = hdr_attr(&hdr, "Encrypted");
    if encr == "Yes" || encr == "1" {
        return Err("needs a registration code".into());
    }
    let u16enc = encs == "UTF-16" || encs == "UTF-16LE";
    if !(encs.is_empty() || encs == "UTF-8" || u16enc) {
        return Err(format!("encoding {}", encs));
    }
    let tw = if u16enc { 2 } else { 1 };
    let nw = if v2 { 8 } else { 4 };
    if p + 5 * nw > b.len() {
        return Err("bad header".into());
    }
    let nblocks = be(&b, p, nw) as usize;
    p += nw;
    let nentries = be(&b, p, nw) as usize;
    p += nw;
    let info_raw = be(&b, p, nw) as usize;
    p += nw;
    let info_size = be(&b, p, nw) as usize;
    p += nw;
    let blocks_size = be(&b, p, nw) as usize;
    p += nw;
    if v2 {
        p += 4;
    }
    let mut info: Option<Vec<u8>> = None;
    if v2 {
        info = block(&b, p, info_size, 0);
    } else if p + info_size <= b.len() {
        info = Some(b[p..p + info_size].to_vec());
    }
    let have_info = match &info {
        Some(i) => info_raw == 0 || i.len() == info_raw,
        None => false,
    };
    p += info_size;

    let mut keys: Vec<(u64, String)> = Vec::new();
    let mut rec: Vec<u8> = Vec::new();

    if !have_info {
        walk(&b, p, nblocks, nentries, u16enc, &mut keys, &mut rec)?;
    } else {
        let info = info.unwrap();
        let key_start = p;
        let mut q = 0usize;
        let mut blocks: Vec<(usize, usize)> = Vec::new();
        for _ in 0..nblocks {
            q += nw;
            for _ in 0..2 {
                if v2 {
                    if q + 2 > info.len() {
                        return Err("bad index".into());
                    }
                    let fl = be(&info, q, 2) as usize;
                    q += 2 + fl * tw + tw;
                } else {
                    if q >= info.len() {
                        return Err("bad index".into());
                    }
                    let fl = info[q] as usize;
                    q += 1 + fl * tw;
                }
            }
            if q + 2 * nw > info.len() {
                return Err("bad index".into());
            }
            let comp = be(&info, q, nw) as usize;
            q += nw;
            let dec = be(&info, q, nw) as usize;
            q += nw;
            blocks.push((comp, dec));
        }
        for (comp, dec) in blocks {
            if let Some(data) = block(&b, p, comp, dec) {
                parse_keys(&data, &mut keys, u16enc, nw, tw);
            }
            p += comp;
        }
        p = key_start + blocks_size;
        if p + nw > b.len() {
            return Err("bad record header".into());
        }
        let nrb = be(&b, p, nw) as usize;
        p += nw * 4;
        let mut rinfo: Vec<(usize, usize)> = Vec::new();
        for _ in 0..nrb {
            if p + 2 * nw > b.len() {
                break;
            }
            let comp = be(&b, p, nw) as usize;
            p += nw;
            let dec = be(&b, p, nw) as usize;
            p += nw;
            rinfo.push((comp, dec));
        }
        for (comp, dec) in rinfo {
            if let Some(d) = block(&b, p, comp, dec) {
                rec.extend_from_slice(&d);
            }
            p += comp;
        }
    }

    let mut title = hdr_attr(&hdr, "Title");
    if title.is_empty() || title.len() > 120 || title.contains('<') {
        title = std::path::Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
    }

    let mut items: Vec<(String, String)> = Vec::with_capacity(keys.len());
    for i in 0..keys.len() {
        let s = keys[i].0 as usize;
        let e = if i + 1 < keys.len() { keys[i + 1].0 as usize } else { rec.len() };
        if s >= e || e > rec.len() {
            continue;
        }
        let mut text = decode_str(&rec, s, e - s, u16enc);
        text = text
            .trim_matches(|c: char| c == '\0' || c == '\r' || c == '\n' || c == ' ')
            .to_string();
        if let Some(rest) = text.strip_prefix("@@@LINK=") {
            text = format!("See: {}", rest.trim());
        }
        let head = clean_head(&keys[i].1);
        let mut body = plain_html(&text);
        let bracket_raw = format!("[{}]", keys[i].1);
        let bracket_head = format!("[{}]", head);
        if body.to_lowercase().starts_with(&bracket_raw.to_lowercase()) {
            body = body[bracket_raw.len()..].to_string();
        } else if body.to_lowercase().starts_with(&bracket_head.to_lowercase()) {
            body = body[bracket_head.len()..].to_string();
        }
        let body = body
            .trim_start_matches(|c: char| c == ' ' || c == '|' || c == '-' || c == '\r' || c == '\n' || c == '\u{A0}')
            .to_string();
        if head.trim().is_empty() || body.trim().is_empty() {
            continue;
        }
        items.push((head.trim().to_string(), body));
    }
    Ok(Mdx { title, items })
}

// Loads one MDX file into the map of normalised headword -> entries.
pub fn load_into(map: &mut HashMap<String, Vec<Entry>>, path: &str) -> Result<(String, usize), String> {
    let m = read_file(path)?;
    let mut added = 0usize;
    for (head, body) in m.items.iter() {
        let (senses, leftover) = crate::model::parse_senses(body, &m.title, head);
        let mut e = Entry {
            head: head.clone(),
            phonetic: crate::model::first_phonetic(body),
            head_ar: String::new(),
            senses,
            sources: Vec::new(),
        };
        e.add_source(&m.title);
        if e.senses.is_empty() && !leftover.is_empty() {
            e.head_ar = leftover.join(crate::model::AR_SEP);
        }
        if e.senses.is_empty() && e.head_ar.is_empty() && e.phonetic.is_empty() {
            continue;
        }
        added += 1;
        let key = crate::model::norm(head);
        let list = map.entry(key).or_default();
        if let Some(first) = list.first_mut() {
            for s in e.senses.iter() {
                first.add_sense(s.clone());
            }
            for src in e.sources.iter() {
                first.add_source(src);
            }
            if first.phonetic.is_empty() {
                first.phonetic = e.phonetic;
            }
            if first.head_ar.is_empty() {
                first.head_ar = e.head_ar;
            }
        } else {
            list.push(e);
        }
    }
    Ok((m.title, added))
}
}

mod index {
// The prebuilt index: one file on disk, memory-mapped, never rebuilt at startup.
//
// Layout: a 32 byte header, a sorted key table (one fixed-size row per headword),
// the key bytes, then the entry records. A lookup is a binary search over the key
// table; the record is decoded only for the headword actually shown.

use crate::model::{norm, Entry, Sense};
use memmap2::Mmap;
use std::fs::File;
use std::io::Write;

const MAGIC: &[u8; 8] = b"HOVRDIX1";
const ROW: usize = 14;

pub struct Index {
    mm: Mmap,
    pub n: u32,
    tbl: usize,
    kblob: usize,
    recs: usize,
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

impl Index {
    pub fn open(path: &std::path::Path) -> Option<Index> {
        let f = File::open(path).ok()?;
        let mm = unsafe { Mmap::map(&f).ok()? };
        if mm.len() < 32 || &mm[0..8] != MAGIC {
            return None;
        }
        let n = u32_at(&mm, 12);
        let tbl = u32_at(&mm, 16) as usize;
        let kblob = u32_at(&mm, 20) as usize;
        let recs = u32_at(&mm, 24) as usize;
        if tbl + (n as usize) * ROW > mm.len() || recs > mm.len() {
            return None;
        }
        Some(Index { mm, n, tbl, kblob, recs })
    }

    fn key(&self, i: usize) -> &[u8] {
        let o = self.tbl + i * ROW;
        let off = u32_at(&self.mm, o) as usize + self.kblob;
        let len = u16_at(&self.mm, o + 4) as usize;
        &self.mm[off..off + len]
    }

    fn rec(&self, i: usize) -> &[u8] {
        let o = self.tbl + i * ROW;
        let off = u32_at(&self.mm, o + 6) as usize + self.recs;
        let len = u32_at(&self.mm, o + 10) as usize;
        &self.mm[off..off + len]
    }

    // First row whose key is >= q.
    fn lower_bound(&self, q: &[u8]) -> usize {
        let (mut lo, mut hi) = (0usize, self.n as usize);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.key(mid) < q {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn exact(&self, q: &str) -> Option<Entry> {
        let k = norm(q);
        let i = self.lower_bound(k.as_bytes());
        if i < self.n as usize && self.key(i) == k.as_bytes() {
            Some(decode_rec(self.rec(i)))
        } else {
            None
        }
    }

    // Headwords that start with what has been typed, shortest first.
    pub fn prefix(&self, q: &str, want: usize) -> Vec<(String, Entry)> {
        let k = norm(q);
        let mut out: Vec<(String, Entry)> = Vec::new();
        if k.is_empty() {
            return out;
        }
        let mut i = self.lower_bound(k.as_bytes());
        let mut seen = 0usize;
        while i < self.n as usize {
            let key = self.key(i);
            if !key.starts_with(k.as_bytes()) {
                break;
            }
            seen += 1;
            if key.len() != k.len() {
                out.push((String::from_utf8_lossy(key).to_string(), decode_rec(self.rec(i))));
            }
            if seen >= want * 6 {
                break;
            }
            i += 1;
        }
        out.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
        out.truncate(want);
        out
    }

    pub fn count(&self) -> u32 {
        self.n
    }
}

fn clean(s: &str) -> String {
    s.replace('\n', " ").replace('\x1f', " ").replace('\x1e', " ").trim().to_string()
}

fn encode_rec(e: &Entry) -> String {
    let mut out = String::new();
    out.push_str(&clean(&e.head));
    out.push('\x1f');
    out.push_str(&clean(&e.phonetic));
    out.push('\x1f');
    out.push_str(&clean(&e.head_ar));
    out.push('\n');
    for s in e.senses.iter() {
        out.push_str(&clean(&s.pos));
        out.push('\x1f');
        out.push_str(&clean(&s.text));
        out.push('\x1f');
        out.push_str(&clean(&s.ar.join(" ")));
        out.push('\x1f');
        out.push_str(&clean(&s.example));
        out.push('\n');
    }
    out.push_str("S\x1f");
    out.push_str(&e.sources.iter().map(|x| clean(x)).collect::<Vec<_>>().join("\x1f"));
    out
}

fn decode_rec(b: &[u8]) -> Entry {
    let text = String::from_utf8_lossy(b);
    let mut lines = text.split('\n');
    let mut e = Entry::default();
    if let Some(first) = lines.next() {
        let f: Vec<&str> = first.split('\x1f').collect();
        e.head = f.first().unwrap_or(&"").to_string();
        e.phonetic = f.get(1).unwrap_or(&"").to_string();
        e.head_ar = f.get(2).unwrap_or(&"").to_string();
    }
    for ln in lines {
        if let Some(rest) = ln.strip_prefix("S\x1f") {
            e.sources = rest.split('\x1f').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
            continue;
        }
        let f: Vec<&str> = ln.split('\x1f').collect();
        let ar = f.get(2).unwrap_or(&"").to_string();
        e.senses.push(Sense {
            pos: f.first().unwrap_or(&"").to_string(),
            text: f.get(1).unwrap_or(&"").to_string(),
            ar: if ar.is_empty() { Vec::new() } else { vec![ar] },
            example: f.get(3).unwrap_or(&"").to_string(),
        });
    }
    e
}

// Writes the index. Entries arrive as (normalised key, entry).
pub fn build(path: &std::path::Path, mut items: Vec<(String, Entry)>) -> std::io::Result<u64> {
    items.retain(|(k, e)| !k.is_empty() && (!e.senses.is_empty() || !e.head_ar.is_empty() || !e.phonetic.is_empty()));
    items.sort_by(|a, b| a.0.cmp(&b.0));
    items.dedup_by(|a, b| a.0 == b.0);

    let n = items.len();
    let mut kblob: Vec<u8> = Vec::with_capacity(n * 8);
    let mut recs: Vec<u8> = Vec::with_capacity(n * 160);
    let mut tbl: Vec<u8> = Vec::with_capacity(n * ROW);
    for (k, e) in items.iter() {
        let kb = k.as_bytes();
        let koff = kblob.len() as u32;
        kblob.extend_from_slice(kb);
        let r = encode_rec(e).into_bytes();
        let roff = recs.len() as u32;
        recs.extend_from_slice(&r);
        tbl.extend_from_slice(&koff.to_le_bytes());
        tbl.extend_from_slice(&(kb.len() as u16).to_le_bytes());
        tbl.extend_from_slice(&roff.to_le_bytes());
        tbl.extend_from_slice(&(r.len() as u32).to_le_bytes());
    }
    let tbl_off = 32usize;
    let kblob_off = tbl_off + tbl.len();
    let recs_off = kblob_off + kblob.len();
    let mut out: Vec<u8> = Vec::with_capacity(recs_off + recs.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&(tbl_off as u32).to_le_bytes());
    out.extend_from_slice(&(kblob_off as u32).to_le_bytes());
    out.extend_from_slice(&(recs_off as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&tbl);
    out.extend_from_slice(&kblob);
    out.extend_from_slice(&recs);

    let tmp = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&out)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(out.len() as u64)
}
}

#[cfg(windows)]
mod ui {
// Painting and page layout: the printed dictionary page, drawn with GDI text so
// Arabic is shaped and laid out by Windows itself, one direction per paragraph.

use crate::model::{mostly_arabic, Entry};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

pub struct Theme {
    pub bg: COLORREF,
    pub card: COLORREF,
    pub sep: COLORREF,
    pub dim: COLORREF,
    pub head: COLORREF,
    pub pos: COLORREF,
    pub trans: COLORREF,
    pub text: COLORREF,
    pub field: COLORREF,
    pub ui: COLORREF,
    pub accent: COLORREF,
}

pub const DARK: Theme = Theme {
    bg: COLORREF(30 | (33 << 8) | (40 << 16)),
    card: COLORREF(38 | (42 << 8) | (51 << 16)),
    sep: COLORREF(55 | (60 << 8) | (72 << 16)),
    dim: COLORREF(140 | (146 << 8) | (160 << 16)),
    head: COLORREF(255 | (200 << 8) | (87 << 16)),
    pos: COLORREF(97 | (175 << 8) | (239 << 16)),
    trans: COLORREF(152 | (215 << 8) | (130 << 16)),
    text: COLORREF(225 | (228 << 8) | (235 << 16)),
    field: COLORREF(46 | (50 << 8) | (60 << 16)),
    ui: COLORREF(255 | (255 << 8) | (255 << 16)),
    accent: COLORREF(52 | (120 << 8) | (246 << 16)),
};

#[derive(Clone)]
pub struct Run {
    pub s: String,
    pub pt: f32,
    pub weight: i32,
    pub italic: bool,
    pub color: COLORREF,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Para,
    Row,
    Pair,
    Rule,
    Space,
}

#[derive(Clone)]
pub struct Para {
    pub runs: Vec<Run>,
    pub indent: i32,
    pub gap: i32,
    pub rtl: bool,
    pub kind: Kind,
}

pub struct Painter {
    pub hdc: HDC,
    pub dpi: i32,
    fonts: Vec<(i32, i32, bool, HFONT)>,
    brushes: Vec<(COLORREF, HBRUSH)>,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl Painter {
    pub fn new(hdc: HDC) -> Painter {
        let mut dpi = 96;
        unsafe {
            let screen = GetDC(None);
            if !screen.is_invalid() {
                dpi = GetDeviceCaps(screen, LOGPIXELSY);
                ReleaseDC(None, screen);
            }
        }
        if dpi <= 0 {
            dpi = 96;
        }
        Painter { hdc, dpi, fonts: Vec::new(), brushes: Vec::new() }
    }

    pub fn px(&self, pt: f32) -> i32 {
        ((pt * self.dpi as f32 / 72.0) + 0.5) as i32
    }

    pub fn font_handle(&mut self, pt: f32, weight: i32, italic: bool) -> HFONT {
        self.font(pt, weight, italic)
    }

    fn font(&mut self, pt: f32, weight: i32, italic: bool) -> HFONT {
        let key = (self.px(pt), weight, italic);
        for (p, w, i, h) in self.fonts.iter() {
            if (*p, *w, *i) == key {
                return *h;
            }
        }
        let h = unsafe {
            CreateFontW(
                -key.0,
                0,
                0,
                0,
                weight,
                if italic { 1u32 } else { 0u32 },
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_TT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
                PCWSTR(wide("Segoe UI").as_ptr()),
            )
        };
        self.fonts.push((key.0, weight, italic, h));
        h
    }

    pub fn brush(&mut self, c: COLORREF) -> HBRUSH {
        for (cc, b) in self.brushes.iter() {
            if *cc == c {
                return *b;
            }
        }
        let b = unsafe { CreateSolidBrush(c) };
        self.brushes.push((c, b));
        b
    }

    pub fn fill(&mut self, r: RECT, c: COLORREF) {
        let b = self.brush(c);
        unsafe {
            FillRect(self.hdc, &r, b);
        }
    }

    pub fn hline(&mut self, x1: i32, x2: i32, y: i32, c: COLORREF) {
        let b = self.brush(c);
        let r = RECT { left: x1, top: y, right: x2, bottom: y + 1 };
        unsafe {
            FillRect(self.hdc, &r, b);
        }
    }

    // A stroked line through the points, for the icons: one weight everywhere, no bitmaps.
    pub fn stroke(&mut self, pts: &[(i32, i32)], w: i32, c: COLORREF) {
        if pts.len() < 2 {
            return;
        }
        unsafe {
            let pen = CreatePen(PS_SOLID, w, c);
            let old = SelectObject(self.hdc, pen);
            let _ = MoveToEx(self.hdc, pts[0].0, pts[0].1, None);
            for q in pts.iter().skip(1) {
                let _ = LineTo(self.hdc, q.0, q.1);
            }
            SelectObject(self.hdc, old);
            let _ = DeleteObject(pen);
        }
    }

    // An open circle: the pen draws it, the inside is left alone.
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, w: i32, c: COLORREF) {
        unsafe {
            let pen = CreatePen(PS_SOLID, w, c);
            let old = SelectObject(self.hdc, pen);
            let brush = GetStockObject(NULL_BRUSH);
            let ob = SelectObject(self.hdc, brush);
            let _ = Ellipse(self.hdc, cx - r, cy - r, cx + r, cy + r);
            SelectObject(self.hdc, ob);
            SelectObject(self.hdc, old);
            let _ = DeleteObject(pen);
        }
    }

    pub fn vline(&mut self, x: i32, y1: i32, y2: i32, c: COLORREF) {
        let b = self.brush(c);
        let r = RECT { left: x, top: y1, right: x + 1, bottom: y2 };
        unsafe {
            FillRect(self.hdc, &r, b);
        }
    }

    // A sense and its Arabic on one line: the English from the left, the Arabic
    // against the right edge, so a translation always reads with its own sense.
    fn pair_split(&mut self, runs: &[Run], w: i32, gap: i32) -> Option<(i32, i32)> {
        if runs.len() < 2 {
            return None;
        }
        let rw = self.measure_run(&runs[runs.len() - 1]);
        if rw > (w * 62) / 100 {
            return None;
        }
        Some((rw, (w - rw - gap).max(80)))
    }

    pub fn measure_pair(&mut self, runs: &[Run], w: i32, gap: i32) -> i32 {
        match self.pair_split(runs, w, gap) {
            Some((rw, lw)) => {
                let lrtl = mostly_arabic(&runs[0].s);
                let hl = self.measure_para(&runs[0], lw, lrtl);
                let hr = self.measure_para(&runs[runs.len() - 1], rw + 4, true);
                hl.max(hr)
            }
            None => {
                let mut h = 0;
                for r in runs.iter() {
                    let rtl = mostly_arabic(&r.s);
                    h += self.measure_para(r, w, rtl);
                }
                h
            }
        }
    }

    pub fn pair(&mut self, runs: &[Run], x: i32, y: i32, w: i32, gap: i32) -> i32 {
        match self.pair_split(runs, w, gap) {
            Some((rw, lw)) => {
                let l = runs[0].clone();
                let r = runs[runs.len() - 1].clone();
                let lrtl = mostly_arabic(&l.s);
                let hl = self.para(&l, x, y, lw, lrtl);
                let hr = self.para(&r, x + w - rw - 4, y, rw + 4, true);
                hl.max(hr)
            }
            None => {
                let mut h = 0;
                for r in runs.iter() {
                    let rtl = mostly_arabic(&r.s);
                    h += self.para(r, x, y + h, w, rtl);
                }
                h
            }
        }
    }

    // One wrapped paragraph. Returns the height it took.
    pub fn para(&mut self, r: &Run, x: i32, y: i32, w: i32, rtl: bool) -> i32 {
        // An empty run has no buffer to hand to DrawTextW: the pointer would be
        // dangling and the call could take the whole window down.
        if r.s.is_empty() {
            return 0;
        }
        let f = self.font(r.pt, r.weight, r.italic);
        let mut text = wide(&r.s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            SetTextColor(self.hdc, r.color);
            SetBkMode(self.hdc, TRANSPARENT);
            // Measure on its own rect: measuring rewrites the rect, and drawing into
            // the rewritten one squeezes the line, which is what broke right alignment.
            let mut calc = RECT { left: x, top: y, right: x + w, bottom: y };
            let mut flags = DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
            if rtl {
                flags |= DT_RTLREADING | DT_RIGHT;
            }
            DrawTextW(self.hdc, &mut text, &mut calc, flags);
            let h = calc.bottom - calc.top;
            let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let mut flags2 = DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
            if rtl {
                flags2 |= DT_RTLREADING | DT_RIGHT;
            }
            DrawTextW(self.hdc, &mut text, &mut rc, flags2);
            SelectObject(self.hdc, old);
            h
        }
    }

    // Several runs on one line, left to right, each measured on its own.
    pub fn row(&mut self, runs: &[Run], x: i32, y: i32, gap: i32) -> (i32, i32) {
        let mut cx = x;
        let mut h = 0;
        for (i, r) in runs.iter().enumerate() {
            if i > 0 {
                cx += gap;
            }
            let w = self.measure_run(r);
            let f = self.font(r.pt, r.weight, r.italic);
            let mut text = wide(&r.s);
            unsafe {
                let old = SelectObject(self.hdc, f);
                SetTextColor(self.hdc, r.color);
                SetBkMode(self.hdc, TRANSPARENT);
                let mut rc = RECT { left: cx, top: y, right: cx + w + 8, bottom: y };
                DrawTextW(self.hdc, &mut text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                let hh = rc.bottom - rc.top;
                if hh > h {
                    h = hh;
                }
                let mut rc2 = RECT { left: cx, top: y, right: cx + w + 8, bottom: y + hh };
                DrawTextW(self.hdc, &mut text, &mut rc2, DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(self.hdc, old);
            }
            cx += w;
        }
        (cx - x, h)
    }

    pub fn measure_run(&mut self, r: &Run) -> i32 {
        if r.s.is_empty() {
            return 0;
        }
        let f = self.font(r.pt, r.weight, r.italic);
        let mut text = wide(&r.s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            DrawTextW(self.hdc, &mut text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(self.hdc, old);
            rc.right - rc.left
        }
    }

    // Height a paragraph takes at this width.
    pub fn measure_para(&mut self, r: &Run, w: i32, rtl: bool) -> i32 {
        if r.s.is_empty() {
            return 0;
        }
        let f = self.font(r.pt, r.weight, r.italic);
        let mut text = wide(&r.s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            let mut rc = RECT { left: 0, top: 0, right: w, bottom: 0 };
            let mut flags = DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
            if rtl {
                flags |= DT_RTLREADING;
            }
            DrawTextW(self.hdc, &mut text, &mut rc, flags);
            SelectObject(self.hdc, old);
            rc.bottom - rc.top
        }
    }

    pub fn measure_text(&mut self, s: &str, pt: f32, weight: i32, italic: bool) -> (i32, i32) {
        if s.is_empty() {
            return (0, self.px(pt) as i32);
        }
        let f = self.font(pt, weight, italic);
        let mut text = wide(s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            DrawTextW(self.hdc, &mut text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(self.hdc, old);
            (rc.right - rc.left, rc.bottom - rc.top)
        }
    }

    pub fn text_at(&mut self, s: &str, x: i32, y: i32, pt: f32, weight: i32, italic: bool, color: COLORREF, rtl: bool) {
        let r = Run { s: s.to_string(), pt, weight, italic, color };
        let w = self.measure_run(&r) + 4;
        let _ = self.para(&r, x, y, w, rtl);
    }
}

// The dictionary page: headword in bold, the phonetic and the part of speech on the
// same line, numbered senses as running text, the Arabic of each sense on its own
// right-to-left line under it, examples in italic, sources small and grey.
pub fn page(entry: &Entry, max_senses: usize, t: &Theme) -> Vec<Para> {
    let mut out: Vec<Para> = Vec::new();
    let mut head_runs: Vec<Run> = vec![Run {
        s: entry.head.clone(),
        pt: 15.5,
        weight: 700,
        italic: false,
        color: t.head,
    }];
    if !entry.phonetic.is_empty() {
        head_runs.push(Run { s: entry.phonetic.clone(), pt: 10.5, weight: 400, italic: false, color: t.dim });
    }
    let mut pos_all: Vec<String> = Vec::new();
    for s in entry.senses.iter() {
        if !s.pos.is_empty() && !pos_all.iter().any(|x| x == &s.pos) {
            pos_all.push(s.pos.clone());
        }
    }
    if !pos_all.is_empty() {
        head_runs.push(Run { s: pos_all.join(", "), pt: 10.5, weight: 700, italic: false, color: t.pos });
    }
    out.push(Para { runs: head_runs, indent: 0, gap: 2, rtl: false, kind: Kind::Row });

    if entry.senses.is_empty() && entry.head_ar.is_empty() {
        out.push(Para {
            runs: vec![Run { s: "no definition in the installed dictionaries".into(), pt: 10.5, weight: 400, italic: true, color: t.dim }],
            indent: 2,
            gap: 2,
            rtl: false,
            kind: Kind::Para,
        });
        return out;
    }

    // Arabic that arrived with no English sense sits under the headword.
    if !entry.head_ar.is_empty() {
        out.push(Para {
            runs: vec![Run { s: entry.head_ar.clone(), pt: 14.0, weight: 400, italic: false, color: t.trans }],
            indent: 26,
            gap: 8,
            rtl: mostly_arabic(&entry.head_ar),
            kind: Kind::Para,
        });
    }

    let mut i = 0;
    for s in entry.senses.iter().take(max_senses) {
        i += 1;
        let ar: Vec<String> = s.ar.iter().filter(|a| !a.is_empty()).cloned().collect();
        if !s.text.is_empty() {
            let text = format!("{}.\u{200E}  {}", i, s.text);
            let en = Run { s: text.clone(), pt: 12.0, weight: 400, italic: false, color: t.text };
            if ar.is_empty() {
                out.push(Para {
                    runs: vec![en],
                    indent: 0,
                    gap: 12,
                    rtl: mostly_arabic(&text),
                    kind: Kind::Para,
                });
            } else {
                // The Arabic sits beside its own sense, on the same line.
                out.push(Para {
                    runs: vec![
                        en,
                        Run { s: ar.join(" "), pt: 14.0, weight: 400, italic: false, color: t.trans },
                    ],
                    indent: 0,
                    gap: 12,
                    rtl: false,
                    kind: Kind::Pair,
                });
            }
        } else if !ar.is_empty() {
            out.push(Para {
                runs: vec![Run { s: ar.join(" "), pt: 14.0, weight: 400, italic: false, color: t.trans }],
                indent: 26,
                gap: 3,
                rtl: true,
                kind: Kind::Para,
            });
        }
        if !s.example.is_empty() {
            out.push(Para {
                runs: vec![Run {
                    s: format!("\u{201C}{}\u{201D}", s.example),
                    pt: 11.0,
                    weight: 400,
                    italic: true,
                    color: t.dim,
                }],
                indent: 34,
                gap: 3,
                rtl: mostly_arabic(&s.example),
                kind: Kind::Para,
            });
        }
    }
    if entry.senses.len() > max_senses {
        out.push(Para {
            runs: vec![Run {
                s: format!("+ {} more in the main window", entry.senses.len() - max_senses),
                pt: 10.0,
                weight: 400,
                italic: false,
                color: t.dim,
            }],
            indent: 0,
            gap: 2,
            rtl: false,
            kind: Kind::Para,
        });
    }
    let src = entry.sources.join(" \u{00B7} ");
    if !src.is_empty() {
        out.push(Para {
            runs: vec![Run { s: src, pt: 9.0, weight: 400, italic: false, color: t.dim }],
            indent: 0,
            gap: 6,
            rtl: false,
            kind: Kind::Para,
        });
    }
    out
}
}

#[cfg(windows)]
mod store {
// Portable state: settings, the lookup history, and the shared saved-word file the
// other dictionary apps on this machine already use.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Settings {
    pub dwell_ms: i64,
    pub hover: bool,
    pub zoom: f32,
    pub width: i32,
    pub height: i32,
    pub trigger: u8,
    pub lang: u8,
    pub panel: u8,
    pub online_defs: bool,
    pub pronounce_auto: bool,
    pub popup_font: String,
    pub popup_size: i32,
    pub popup_color: u8,
    pub compact_popup: bool,
    pub compact_window: bool,
    pub use_online: bool,
    pub ocr: bool,
    pub start_windows: bool,
    pub theme: u8,
    pub voice: u8,
    pub speech_rate: i32,
    pub audio_dir: String,
    pub tts_cmd: String,
    pub pins: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dwell_ms: 450,
            hover: true,
            zoom: 1.0,
            width: 980,
            height: 760,
            trigger: 0,
            lang: 0,
            panel: 0,
            online_defs: false,
            pronounce_auto: true,
            popup_font: "Segoe UI".to_string(),
            popup_size: 100,
            popup_color: 0,
            compact_popup: false,
            compact_window: false,
            use_online: false,
            ocr: true,
            start_windows: false,
            theme: 0,
            voice: 0,
            speech_rate: 0,
            audio_dir: String::new(),
            tts_cmd: String::new(),
            pins: Vec::new(),
        }
    }
}

fn json_get<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{}\"", key);
    let i = s.find(&pat)?;
    let rest = &s[i + pat.len()..];
    let c = rest.find(':')?;
    let rest = rest[c + 1..].trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let e = stripped.find('"')?;
        return Some(&stripped[..e]);
    }
    let e = rest.find(|c: char| c == ',' || c == '}' || c == '\n').unwrap_or(rest.len());
    Some(rest[..e].trim())
}

fn json_bool(s: &str, key: &str) -> Option<bool> {
    json_get(s, key).map(|v| v == "true" || v == "1")
}

fn json_num<T: std::str::FromStr>(s: &str, key: &str) -> Option<T> {
    json_get(s, key).and_then(|x| x.parse().ok())
}

pub fn load_settings(dir: &Path) -> Settings {
    let mut s = Settings::default();
    let p = dir.join("hoverdict.json");
    if let Ok(t) = std::fs::read_to_string(&p) {
        if let Some(v) = json_num(&t, "dwell_ms") { s.dwell_ms = v; }
        if let Some(v) = json_bool(&t, "hover") { s.hover = v; }
        if let Some(v) = json_num(&t, "zoom") { s.zoom = v; }
        if let Some(v) = json_num(&t, "width") { s.width = v; }
        if let Some(v) = json_num(&t, "height") { s.height = v; }
        if let Some(v) = json_num(&t, "trigger") { s.trigger = v; }
        if let Some(v) = json_num(&t, "lang") { s.lang = v; }
        if let Some(v) = json_num(&t, "panel") { s.panel = v; }
        if let Some(v) = json_bool(&t, "online_defs") { s.online_defs = v; }
        if let Some(v) = json_bool(&t, "pronounce_auto") { s.pronounce_auto = v; }
        if let Some(v) = json_get(&t, "popup_font") { s.popup_font = v.to_string(); }
        if let Some(v) = json_num(&t, "popup_size") { s.popup_size = v; }
        if let Some(v) = json_num(&t, "popup_color") { s.popup_color = v; }
        if let Some(v) = json_bool(&t, "compact_popup") { s.compact_popup = v; }
        if let Some(v) = json_bool(&t, "compact_window") { s.compact_window = v; }
        if let Some(v) = json_bool(&t, "use_online") { s.use_online = v; }
        if let Some(v) = json_bool(&t, "ocr") { s.ocr = v; }
        if let Some(v) = json_bool(&t, "start_windows") { s.start_windows = v; }
        if let Some(v) = json_num(&t, "theme") { s.theme = v; }
        if let Some(v) = json_num(&t, "voice") { s.voice = v; }
        if let Some(v) = json_num(&t, "speech_rate") { s.speech_rate = v; }
        if let Some(v) = json_get(&t, "audio_dir") { s.audio_dir = v.to_string(); }
        if let Some(v) = json_get(&t, "tts_cmd") { s.tts_cmd = v.to_string(); }
        s.pins = crate::app::dictpaths::json_strings_after(&t, "pins");
    }
    s
}

pub fn save_settings(dir: &Path, s: &Settings) {
    let p = dir.join("hoverdict.json");
    let mut pins = String::new();
    for (i, pin) in s.pins.iter().enumerate() {
        if i > 0 {
            pins.push_str(", ");
        }
        pins.push_str(&format!("\"{}\"", esc(pin)));
    }
    let t = format!(
        "{{\n  \"dwell_ms\": {},\n  \"hover\": {},\n  \"zoom\": {},\n  \"width\": {},\n  \"height\": {},\n  \"trigger\": {},\n  \"lang\": {},\n  \"panel\": {},\n  \"online_defs\": {},\n  \"pronounce_auto\": {},\n  \"popup_font\": \"{}\",\n  \"popup_size\": {},\n  \"popup_color\": {},\n  \"compact_popup\": {},\n  \"compact_window\": {},\n  \"use_online\": {},\n  \"ocr\": {},\n  \"start_windows\": {},\n  \"theme\": {},\n  \"voice\": {},\n  \"speech_rate\": {},\n  \"audio_dir\": \"{}\",\n  \"tts_cmd\": \"{}\",\n  \"pins\": [{}]\n}}\n",
        s.dwell_ms, s.hover, s.zoom, s.width, s.height, s.trigger, s.lang, s.panel,
        s.online_defs, s.pronounce_auto, esc(&s.popup_font), s.popup_size, s.popup_color,
        s.compact_popup, s.compact_window, s.use_online, s.ocr, s.start_windows, s.theme,
        s.voice, s.speech_rate, esc(&s.audio_dir), esc(&s.tts_cmd), pins
    );
    let _ = std::fs::write(p, t);
}

pub fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out
}

// ---- saved words: the portable saved.tsv in the data folder ----

pub fn favs_path(dir: &Path) -> PathBuf {
    dir.join("saved.tsv")
}

pub fn load_favs(dir: &Path) -> Vec<crate::app::Fav> {
    let mut out = Vec::new();
    if let Ok(t) = std::fs::read_to_string(favs_path(dir)) {
        for line in t.lines() {
            let mut p = line.split('\t');
            let word = p.next().unwrap_or("").trim();
            if word.is_empty() {
                continue;
            }
            let meaning = p.next().unwrap_or("").trim().to_string();
            let saved = p.next().unwrap_or("").trim().to_string();
            out.push(crate::app::Fav { word: word.to_string(), meaning, saved });
        }
    }
    out
}

pub fn save_favs(dir: &Path, favs: &[crate::app::Fav]) {
    let mut t = String::new();
    for f in favs.iter() {
        t.push_str(&format!(
            "{}\t{}\t{}\n",
            f.word.replace('\t', " "),
            f.meaning.replace('\t', " ").replace('\n', " "),
            f.saved
        ));
    }
    let _ = std::fs::write(favs_path(dir), t);
}

// ---- history: what he looked up, newest first, counted ----

pub struct HistItem {
    pub word: String,
    pub last: i64,
    pub count: i64,
}

pub fn history_path(dir: &Path) -> PathBuf {
    dir.join("history.tsv")
}

pub fn load_history(dir: &Path) -> Vec<HistItem> {
    let mut out = Vec::new();
    if let Ok(t) = std::fs::read_to_string(history_path(dir)) {
        for line in t.lines() {
            let mut p = line.split('\t');
            let word = p.next().unwrap_or("").trim();
            if word.is_empty() {
                continue;
            }
            let last = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let count = p.next().and_then(|x| x.parse().ok()).unwrap_or(1);
            out.push(HistItem { word: word.to_string(), last, count });
        }
    }
    out.sort_by(|a, b| b.last.cmp(&a.last));
    out
}

pub fn note_lookup(dir: &Path, hist: &mut Vec<HistItem>, word: &str) {
    let w = word.trim();
    if w.is_empty() || w.chars().count() > 60 {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut found = false;
    for h in hist.iter_mut() {
        if h.word.eq_ignore_ascii_case(w) {
            h.last = now;
            h.count += 1;
            found = true;
            break;
        }
    }
    if !found {
        hist.insert(0, HistItem { word: w.to_string(), last: now, count: 1 });
    }
    hist.sort_by(|a, b| b.last.cmp(&a.last));
    hist.truncate(2000);
    let mut t = String::new();
    for h in hist.iter() {
        t.push_str(&format!("{}\t{}\t{}\n", h.word.replace('\t', " "), h.last, h.count));
    }
    let _ = std::fs::write(history_path(dir), t);
}

// ---- memorisation: the shared word-state file other dictionary apps read ----

pub fn vocab_path() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(appdata).join("VidLingoDictionaries").join("shared-vocab.json"))
}

pub fn saved_state(word: &str) -> String {
    let p = match vocab_path() {
        Some(p) => p,
        None => return String::new(),
    };
    let t = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(_) => return String::new(),
    };
    let w = word.trim().to_lowercase();
    if w.is_empty() {
        return String::new();
    }
    // The file is a flat list of word objects; find the one whose word matches.
    let mut rest = t.as_str();
    while let Some(i) = rest.find("\"word\"") {
        rest = &rest[i + 6..];
        let c = match rest.find(':') {
            Some(c) => c,
            None => break,
        };
        let after = rest[c + 1..].trim_start();
        if !after.starts_with('"') {
            continue;
        }
        let body = &after[1..];
        let end = match body.find('"') {
            Some(e) => e,
            None => break,
        };
        let found = body[..end].trim().to_lowercase();
        let obj_end = body[end..].find('}').map(|x| end + x).unwrap_or(body.len());
        let obj = &body[end..obj_end];
        if found == w {
            if let Some(s) = json_get(obj, "state") {
                return s.to_string();
            }
            return String::new();
        }
        rest = &body[obj_end..];
    }
    String::new()
}

// Every word in the memorisation list, read once for the history page. The state
// the other dictionary apps use for "in memorisation" is "tolearn".
pub fn memorised() -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(p) = vocab_path() {
        paths.push(p);
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        paths.push(PathBuf::from(appdata).join("VidLingo").join("shared-vocab.json"));
    }
    for p in paths {
        let t = match std::fs::read_to_string(&p) {
            Ok(t) => t,
            Err(_) => continue,
        };
        for obj in split_objects(&t) {
            let st = json_get(&obj, "state").unwrap_or("").trim().to_string();
            if st.is_empty() {
                continue;
            }
            if let Some(w) = json_get(&obj, "word") {
                let w = w.trim().to_lowercase();
                if !w.is_empty() {
                    out.insert(w);
                }
            }
        }
    }
    out
}

// Adds the word to the memorisation list in the shared file, keeping every field
// this app does not use exactly as it was.
pub fn set_state(word: &str, state: &str) -> std::io::Result<()> {
    let p = match vocab_path() {
        Some(p) => p,
        None => return Ok(()),
    };
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let t = std::fs::read_to_string(&p).unwrap_or_else(|_| "{\n  \"format\": 1,\n  \"words\": []\n}\n".to_string());
    let w = word.trim();
    if w.is_empty() {
        return Ok(());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let lang = if crate::model::is_arabic(w) { "ar" } else { "en" };
    let key = format!("{}|{}", lang, w.to_lowercase());
    let mut objs: Vec<String> = split_objects(&t);
    let mut done = false;
    for o in objs.iter_mut() {
        if object_key(o) == key {
            *o = set_field(o, "state", state);
            *o = set_field(o, "updated", &now.to_string());
            *o = set_field(o, "source", "hoverdict");
            done = true;
            break;
        }
    }
    if !done {
        let o = format!(
            "{{\"word\":\"{}\",\"lang\":\"{}\",\"state\":\"{}\",\"saved\":false,\"added\":{},\"updated\":{},\"source\":\"hoverdict\"}}",
            json_escape(w),
            lang,
            json_escape(state),
            now,
            now
        );
        objs.push(o);
    }
    let mut out = String::from("{\n  \"format\": 1,\n  \"words\": [\n");
    for (i, o) in objs.iter().enumerate() {
        out.push_str("    ");
        out.push_str(o);
        if i + 1 < objs.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

fn split_objects(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let b: Vec<char> = t.chars().collect();
    let mut depth = 0;
    let mut cur = String::new();
    let mut in_str = false;
    let mut esc = false;
    for c in b {
        if in_str {
            cur.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                if depth >= 1 {
                    cur.push(c);
                }
            }
            '{' => {
                depth += 1;
                if depth == 2 {
                    cur.clear();
                }
                if depth >= 2 {
                    cur.push(c);
                }
            }
            '}' => {
                if depth >= 2 {
                    cur.push(c);
                }
                depth -= 1;
                if depth == 1 && !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
            }
            _ => {
                if depth >= 2 {
                    cur.push(c);
                }
            }
        }
    }
    out
}

fn object_key(o: &str) -> String {
    let w = json_get(o, "word").unwrap_or("").trim().to_lowercase();
    let l = json_get(o, "lang").unwrap_or("en").trim().to_lowercase();
    format!("{}|{}", l, w)
}

fn set_field(o: &str, key: &str, val: &str) -> String {
    let pat = format!("\"{}\"", key);
    if let Some(i) = o.find(&pat) {
        let rest = &o[i + pat.len()..];
        if let Some(c) = rest.find(':') {
            let after = &rest[c + 1..];
            let trimmed = after.trim_start();
            let lead = after.len() - trimmed.len();
            let end = if trimmed.starts_with('"') {
                trimmed[1..].find('"').map(|e| e + 2).unwrap_or(trimmed.len())
            } else {
                trimmed.find(|c: char| c == ',' || c == '}').unwrap_or(trimmed.len())
            };
            let newval = if val.parse::<i64>().is_ok() { val.to_string() } else { format!("\"{}\"", json_escape(val)) };
            let mut s = String::new();
            s.push_str(&o[..i + pat.len() + c + 1 + lead]);
            s.push_str(&newval);
            s.push_str(&trimmed[end..]);
            return s;
        }
    }
    // Insert before the closing brace.
    let mut s = o.to_string();
    if let Some(p) = s.rfind('}') {
        let newval = if val.parse::<i64>().is_ok() { val.to_string() } else { format!("\"{}\"", json_escape(val)) };
        let sep = if s[..p].trim_end().ends_with('{') { "" } else { "," };
        s.insert_str(p, &format!("{}\"{}\":{}", sep, key, newval));
    }
    s
}

pub fn map_len(m: &BTreeMap<String, i64>) -> usize {
    m.len()
}
}

#[cfg(windows)]
mod shot {
// PNG output for the UI check: the window is painted into a bitmap and written
// straight out, so the picture is the same pixels the window shows.

use std::io::Write;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc = table[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn chunk(out: &mut Vec<u8>, typ: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut with_type = Vec::with_capacity(4 + body.len());
    with_type.extend_from_slice(typ);
    with_type.extend_from_slice(body);
    out.extend_from_slice(&with_type);
    out.extend_from_slice(&crc32(&with_type).to_be_bytes());
}

// bgra: 32 bit pixels, top row first.
pub fn write_png(path: &str, w: i32, h: i32, bgra: &[u8]) -> std::io::Result<()> {
    let mut raw: Vec<u8> = Vec::with_capacity((w * h * 3 + h) as usize);
    for y in 0..h as usize {
        raw.push(0);
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            raw.push(bgra[i + 2]);
            raw.push(bgra[i + 1]);
            raw.push(bgra[i]);
        }
    }
    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    let mut f = std::fs::File::create(path)?;
    f.write_all(&out)?;
    Ok(())
}

pub struct Surface {
    pub dc: HDC,
    pub bits: *mut u8,
    pub w: i32,
    pub h: i32,
    dib: HBITMAP,
    old: HGDIOBJ,
    screen: HDC,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Surface> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(dc, dib);
            Some(Surface { dc, bits: bits as *mut u8, w, h, dib, old, screen })
        }
    }

    pub fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }

    pub fn save(&self, path: &str) -> std::io::Result<()> {
        write_png(path, self.w, self.h, self.pixels())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.dc);
            ReleaseDC(None, self.screen);
        }
    }
}

pub fn _unused(_: HWND) {}
}

#[cfg(windows)]
mod ocr;

#[cfg(windows)]
mod hover {
// The word under the mouse: a low level mouse hook to know when the pointer rests,
// and UI Automation to read the word at that point out of the window underneath.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, BSTR};

pub static PX: AtomicI64 = AtomicI64::new(-1);
pub static PY: AtomicI64 = AtomicI64::new(-1);
pub static MOVED: AtomicI64 = AtomicI64::new(0);
pub static STARTED: AtomicBool = AtomicBool::new(false);

static HOOK: Mutex<isize> = Mutex::new(0);
// What the OCR stage did last, so the window can write it into the log.
pub static OCRLOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = wparam.0 as u32;
        if m == WM_MOUSEMOVE {
            let ms = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            PX.store(ms.pt.x as i64, Ordering::Relaxed);
            PY.store(ms.pt.y as i64, Ordering::Relaxed);
            MOVED.store(now_ms(), Ordering::Relaxed);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub fn now_ms() -> i64 {
    unsafe { GetTickCount64() as i64 }
}

pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0);
        if let Ok(h) = h {
            *HOOK.lock().unwrap() = h.0 as isize;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn cursor() -> (i32, i32) {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        (p.x, p.y)
    }
}

fn clean_word(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    // UI Automation hands back the word, sometimes with the line around it.
    let mut best = String::new();
    for part in t.split(|c: char| c.is_whitespace() || c == '\u{00A0}') {
        let w: String = part
            .trim_matches(|c: char| {
                !(c.is_alphanumeric() || c == '\'' || c == '-' || c == '\u{2019}' || (0x0600..=0x06FF).contains(&(c as u32)))
            })
            .to_string();
        if w.chars().count() > best.chars().count() {
            best = w;
        }
    }
    if best.chars().count() < 2 || best.chars().count() > 40 {
        return None;
    }
    Some(best)
}

// The word at a screen point, through UI Automation's text pattern.
pub fn word_at(x: i32, y: i32) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let pt = POINT { x, y };
        let el = uia.ElementFromPoint(pt).ok()?;
        let pat: IUIAutomationTextPattern = el.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let range = pat.RangeFromPoint(pt).ok()?;
        let text: BSTR = range.GetText(-1).ok()?;
        let s = text.to_string();
        if let Some(w) = clean_word(&s) {
            return Some(w);
        }
        None
    }
}

pub fn _unused(_: HWND) {}
}

#[cfg(windows)]
mod app {
// The window, the search box, the printed page, the hover popup and the UI check.

use crate::index::Index;
use crate::model::Entry;
use crate::shot::Surface;
use crate::store::{self, HistItem, Settings};
use crate::ui::{self, Kind, Painter, Para, Run, DARK};
use dictpaths::*;
use crate::{build_index, dict_files};
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_HOVER: u32 = WM_APP + 1;
const WM_INDEXED: u32 = WM_APP + 2;
const WM_SCAN: u32 = WM_APP + 3;
// What the first-run search of the user's own folders found.
static SCAN: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);
// What the first-run index build found, handed back to the window thread.
static BUILD: std::sync::Mutex<Option<(usize, usize, f64)>> = std::sync::Mutex::new(None);
const PAD: i32 = 26;
const HEAD_H: i32 = 62;
// The shell above the search row: icon bar, tab bar, bookmark bar.
const MENU_H: i32 = 24;
const ICON_H: i32 = 42;
// The bar is hidden on a narrow window, as the .NET build does.
const ICON_MIN_W: i32 = 620;

// Every icon is drawn here on a 16 px grid with one stroke weight, so it stays crisp at
// any scale and costs nothing on disk.
fn draw_icon(p: &mut Painter, id: u16, r: RECT, c: COLORREF) {
    let ox = (r.left + r.right) / 2 - 8;
    let oy = (r.top + r.bottom) / 2 - 8;
    let w = 2;
    let seg = |p: &mut Painter, pts: &[(f32, f32)]| {
        let v: Vec<(i32, i32)> = pts
            .iter()
            .map(|&(x, y)| (ox + x.round() as i32, oy + y.round() as i32))
            .collect();
        p.stroke(&v, w, c);
    };
    match id {
        CMD_PAGE_SEARCH => {
            p.circle(ox + 7, oy + 7, 5, w, c);
            seg(p, &[(10.2, 10.2), (13.6, 13.6)]);
        }
        CMD_SAVE_WORD => {
            seg(p, &[(8.0, 2.2), (9.9, 5.9), (14.0, 6.4), (11.0, 9.3), (11.8, 13.6), (8.0, 11.4), (4.2, 13.6), (5.0, 9.3), (2.0, 6.4), (6.1, 5.9), (8.0, 2.2)]);
        }
        CMD_SPEAK => {
            seg(p, &[(2.0, 6.0), (5.0, 6.0), (8.0, 3.0), (8.0, 13.0), (5.0, 10.0), (2.0, 10.0), (2.0, 6.0)]);
            seg(p, &[(10.4, 5.8), (12.0, 8.0), (10.4, 10.2)]);
            seg(p, &[(12.4, 3.6), (14.4, 8.0), (12.4, 12.4)]);
        }
        CMD_PAGE_FAV => {
            seg(p, &[(4.0, 2.5), (12.0, 2.5), (12.0, 14.0), (8.0, 10.6), (4.0, 14.0), (4.0, 2.5)]);
        }
        CMD_PAGE_QUIZ => {
            p.circle(ox + 8, oy + 8, 6, w, c);
            seg(p, &[(5.9, 6.2), (8.0, 4.6), (10.1, 6.2), (8.7, 7.9), (8.7, 9.2)]);
            p.fill(RECT { left: ox + 8, top: oy + 11, right: ox + 9, bottom: oy + 12 }, c);
        }
        CMD_PAGE_HISTORY => {
            p.circle(ox + 8, oy + 8, 6, w, c);
            seg(p, &[(8.0, 4.6), (8.0, 8.0), (10.6, 9.4)]);
        }
        CMD_PAGE_DICTS => {
            seg(p, &[(2.5, 3.0), (6.5, 3.0), (6.5, 13.0), (2.5, 13.0), (2.5, 3.0)]);
            seg(p, &[(9.5, 3.0), (13.5, 3.0), (13.5, 13.0), (9.5, 13.0), (9.5, 3.0)]);
            seg(p, &[(2.5, 6.0), (6.5, 6.0)]);
            seg(p, &[(9.5, 6.0), (13.5, 6.0)]);
        }
        CMD_PAGE_SETTINGS => {
            p.circle(ox + 8, oy + 8, 3, w, c);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::PI / 4.0;
                seg(p, &[(8.0 + a.cos() * 4.8, 8.0 + a.sin() * 4.8), (8.0 + a.cos() * 6.6, 8.0 + a.sin() * 6.6)]);
            }
        }
        CMD_WEB => {
            p.circle(ox + 8, oy + 8, 6, w, c);
            seg(p, &[(8.0, 2.0), (8.0, 14.0)]);
            seg(p, &[(2.0, 8.0), (14.0, 8.0)]);
            seg(p, &[(3.4, 5.0), (12.6, 5.0)]);
            seg(p, &[(3.4, 11.0), (12.6, 11.0)]);
        }
        CMD_SMALLER | CMD_BIGGER => {
            seg(p, &[(2.5, 11.5), (5.5, 4.5), (8.5, 11.5)]);
            seg(p, &[(3.7, 8.6), (7.3, 8.6)]);
            seg(p, &[(10.5, 8.0), (14.5, 8.0)]);
            if id == CMD_BIGGER {
                seg(p, &[(12.5, 6.0), (12.5, 10.0)]);
            }
        }
        _ => {}
    }
}
const TABS_H: i32 = 30;
const BOOK_H: i32 = 26;
const SEARCH_H: i32 = 64;

// The menu bar, drawn in the window like the .NET menu strip. An id of 0 is a separator,
// and the third field says whether the item is live in this build yet.
pub const MENUS: [(&str, &[(u16, &str, bool)]); 5] = [
    ("File", &[
        (CMD_NEW_TAB, "New tab", true),
        (CMD_CLOSE_TAB, "Close tab", true),
        (0, "", false),
        (CMD_EXPORT_SAVED, "Export saved words to CSV...", false),
        (CMD_IMPORT_LIST, "Import a word list...", false),
        (0, "", false),
        (CMD_EXIT, "Exit", true),
    ]),
    ("Edit", &[
        (CMD_COPY_WORD, "Copy the word", false),
        (CMD_COPY_DEF, "Copy the definition", false),
        (CMD_CLEAR_BOX, "Clear the search box", true),
        (CMD_CLEAR_HISTORY, "Clear the lookup history", true),
    ]),
    ("View", &[
        (CMD_VIEW_FULL, "Full mode", true),
        (CMD_VIEW_COMPACT, "Compact mode", false),
        (0, "", false),
        (CMD_THEME_DARK, "Theme: Dark", false),
        (CMD_THEME_LIGHT, "Theme: Light", false),
        (CMD_THEME_VERBACE, "Theme: Verbace-like", false),
        (0, "", false),
        (CMD_BIGGER, "Bigger text", false),
        (CMD_SMALLER, "Smaller text", false),
    ]),
    ("Tools", &[
        (CMD_DIAG, "Diagnostics...", true),
        (CMD_PAUSE_HOVER, "Pause hover for 30 minutes", false),
        (CMD_OPEN_DICT_DIR, "Open the dictionaries folder", true),
        (CMD_RELOAD_DICTS, "Reload dictionaries", true),
        (CMD_PACKS, "Dictionary packs...", false),
    ]),
    ("Help", &[
        (CMD_ABOUT, "About HoverDict", true),
        (CMD_SHORTCUTS, "Keyboard shortcuts", false),
    ]),
];

// Commands the menu and the icon bar send.
const CMD_NEW_TAB: u16 = 1001;
const CMD_CLOSE_TAB: u16 = 1002;
const CMD_EXPORT_SAVED: u16 = 1003;
const CMD_IMPORT_LIST: u16 = 1004;
const CMD_EXIT: u16 = 1005;
const CMD_COPY_WORD: u16 = 1011;
const CMD_COPY_DEF: u16 = 1012;
const CMD_CLEAR_BOX: u16 = 1013;
const CMD_CLEAR_HISTORY: u16 = 1014;
const CMD_VIEW_FULL: u16 = 1021;
const CMD_VIEW_COMPACT: u16 = 1022;
const CMD_THEME_DARK: u16 = 1023;
const CMD_THEME_LIGHT: u16 = 1024;
const CMD_THEME_VERBACE: u16 = 1025;
const CMD_BIGGER: u16 = 1026;
const CMD_SMALLER: u16 = 1027;
const CMD_DIAG: u16 = 1031;
const CMD_PAUSE_HOVER: u16 = 1032;
const CMD_OPEN_DICT_DIR: u16 = 1033;
const CMD_RELOAD_DICTS: u16 = 1034;
const CMD_PACKS: u16 = 1035;
const CMD_ABOUT: u16 = 1041;
const CMD_SHORTCUTS: u16 = 1042;
const CMD_PAGE_SEARCH: u16 = 1051;
const CMD_PAGE_FAV: u16 = 1052;
const CMD_PAGE_QUIZ: u16 = 1053;
const CMD_PAGE_HISTORY: u16 = 1054;
const CMD_PAGE_DICTS: u16 = 1055;
const CMD_PAGE_SETTINGS: u16 = 1056;
const CMD_ADD_FOLDER: u16 = 1061;
const CMD_ADD_FILES: u16 = 1062;
const CMD_SAVE_WORD: u16 = 1063;
const CMD_SPEAK: u16 = 1064;
const CMD_WEB: u16 = 1065;
const CMD_MENU_ALL: u16 = 1066;
const CMD_REMOVE_DICT: u16 = 1067;
const CMD_PIN_FOLDER: u16 = 1068;
const CMD_PIN_RECENT: u16 = 1069;
const CMD_FAV_OPEN: u16 = 1071;
const CMD_FAV_LOOKUP: u16 = 1072;
const CMD_FAV_DELETE: u16 = 1073;
const CMD_FAV_EXPORT: u16 = 1074;
const CMD_FAV_FILTER: u16 = 1075;
const CMD_QUIZ_NEXT: u16 = 1076;
const CMD_QUIZ_ANSWER: u16 = 1080;
const EN_CHANGE: u32 = 0x0300;

#[derive(PartialEq, Clone, Copy)]
pub enum View {
    Search,
    History,
    Dictionaries,
    Settings,
    Favourites,
    Quiz,
}

#[derive(Clone)]
pub struct Tab {
    pub title: String,
    pub query: String,
    pub view: View,
    pub scroll: i32,
}

pub struct App {
    pub dir: PathBuf,
    pub settings: Settings,
    pub idx: Option<Index>,
    pub query: String,
    pub hits: Vec<(String, Entry)>,
    pub entry: Option<Entry>,
    pub page: Vec<Para>,
    pub page_h: i32,
    pub scroll: i32,
    pub chips: Vec<(String, RECT)>,
    pub hist_chip: RECT,
    pub add_dir_chip: RECT,
    pub add_file_chip: RECT,
    pub scanning: bool,
    pub icon_rects: Vec<(u16, RECT)>,
    // The bar's height this paint: zero when the window is too narrow for it.
    pub icons_h: i32,
    // Icon names, shown as a tip after a short dwell.
    pub icon_tips: Vec<(u16, RECT, &'static str)>,
    pub hover_icon: Option<u16>,
    pub hover_since: i64,
    pub tip: Option<(&'static str, RECT)>,
    pub tab_rects: Vec<(usize, RECT)>,
    pub newtab_rect: RECT,
    pub closetab_rect: RECT,
    pub book_rects: Vec<(String, RECT)>,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub pins: Vec<String>,
    pub menu_open: Option<usize>,
    pub menu_rects: Vec<RECT>,
    pub drop_rects: Vec<(u16, RECT)>,
    pub hist_rows: Vec<(String, RECT, RECT)>,
    pub hist_mem: std::collections::HashSet<String>,
    pub hist_off: usize,
    pub hist: Vec<HistItem>,
    pub view: View,
    pub dict_rows: Vec<(String, String, String, String)>,
    pub dict_sel: Option<usize>,
    pub favs: Vec<Fav>,
    pub fav_sel: Option<usize>,
    pub fav_filter: u8,
    pub quiz: Quiz,
    pub page_btn: Vec<(u16, RECT)>,
    pub page_row: Vec<(usize, RECT)>,
    pub fav_rows: Vec<usize>,
    pub pin_btn: Vec<(u16, RECT)>,
    pub closetab_rects: Vec<(usize, RECT)>,
    pub search_box: RECT,
    pub shell: i32,
    pub rng: u64,
    pub status: String,
    pub building: bool,
    pub count_line: String,
    pub hwnd: HWND,
    pub edit: HWND,
    pub popup: HWND,
    pub popup_word: String,
    pub popup_page: Vec<Para>,
    pub popup_h: i32,
    pub popup_w: i32,
    pub popup_rect: RECT,
    pub show_popup: bool,
    pub offscreen: bool,
    pub t_open: f64,
    pub t_build: f64,
    pub t_search: f64,
    pub t_paint: f64,
    pub t_popup: f64,
    pub t_ready: f64,
    pub log: Vec<String>,
    pub hover_on: bool,
    pub last_hover: String,
    // A word this build paints on the real screen, so the reader has something true to read.
    pub probe: Option<(i32, i32, String)>,
    pub dwell_start: i64,
    pub dwell_pt: (i32, i32),
    pub hover_busy: bool,
    pub popup_shown_at: i64,
    pub start_tick: i64,
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

// "3 h ago" rather than a clock time: no timezone guess, and it reads at a glance.
fn age_text(ms: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let s = ((now - ms).max(0)) / 1000;
    if s < 90 {
        "just now".to_string()
    } else if s < 3600 {
        format!("{} min ago", s / 60)
    } else if s < 86400 {
        format!("{} h ago", s / 3600)
    } else {
        format!("{} d ago", s / 86400)
    }
}

fn filetime_ms(ft: FILETIME) -> i64 {
    ((ft.dwHighDateTime as i64) << 32 | ft.dwLowDateTime as i64) / 10_000
}

// Milliseconds since this process was created: the real launch to first keystroke.
fn since_launch_ms() -> f64 {
    unsafe {
        let mut c = FILETIME::default();
        let mut e = FILETIME::default();
        let mut k = FILETIME::default();
        let mut u = FILETIME::default();
        if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).is_err() {
            return 0.0;
        }
        let now = GetSystemTimePreciseAsFileTime();
        (filetime_ms(now) - filetime_ms(c)) as f64
    }
}

// A painter on a screen DC, for measuring before anything is painted.
fn measure<T>(f: impl FnOnce(&mut Painter) -> T) -> T {
    unsafe {
        let dc = GetDC(None);
        let mut p = Painter::new(dc);
        let r = f(&mut p);
        ReleaseDC(None, dc);
        r
    }
}

impl App {
    fn new(dir: PathBuf) -> App {
        let settings = store::load_settings(&dir);
        let pins = settings.pins.clone();
        App {
            dir: dir.clone(),
            settings,
            idx: None,
            query: String::new(),
            hits: Vec::new(),
            entry: None,
            page: Vec::new(),
            page_h: 0,
            scroll: 0,
            chips: Vec::new(),
            add_dir_chip: RECT::default(),
            add_file_chip: RECT::default(),
            scanning: false,
            icon_rects: Vec::new(),
            icons_h: ICON_H,
            icon_tips: Vec::new(),
            hover_icon: None,
            hover_since: 0,
            tip: None,
            tab_rects: Vec::new(),
            newtab_rect: RECT::default(),
            closetab_rect: RECT::default(),
            book_rects: Vec::new(),
            tabs: vec![Tab { title: "Search".into(), query: String::new(), view: View::Search, scroll: 0 }],
            tab: 0,
            pins,
            menu_open: None,
            menu_rects: Vec::new(),
            drop_rects: Vec::new(),
            hist_chip: RECT::default(),
            hist_rows: Vec::new(),
            hist_mem: std::collections::HashSet::new(),
            hist_off: 0,
            hist: store::load_history(&dir),
            view: View::Search,
            dict_rows: Vec::new(),
            dict_sel: None,
            favs: store::load_favs(&dir),
            fav_sel: None,
            fav_filter: 0,
            quiz: Quiz::default(),
            page_btn: Vec::new(),
            page_row: Vec::new(),
            fav_rows: Vec::new(),
            pin_btn: Vec::new(),
            closetab_rects: Vec::new(),
            search_box: RECT::default(),
            shell: 0,
            rng: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as u64 | 1).unwrap_or(88172645463325252),
            status: String::new(),
            building: false,
            count_line: String::new(),
            hwnd: HWND::default(),
            edit: HWND::default(),
            popup: HWND::default(),
            popup_word: String::new(),
            popup_page: Vec::new(),
            popup_h: 0,
            popup_w: 420,
            popup_rect: RECT::default(),
            show_popup: false,
            offscreen: false,
            t_open: 0.0,
            t_build: 0.0,
            t_search: 0.0,
            t_paint: 0.0,
            t_popup: 0.0,
            t_ready: 0.0,
            log: Vec::new(),
            hover_on: true,
            last_hover: String::new(),
            probe: None,
            dwell_start: 0,
            dwell_pt: (0, 0),
            hover_busy: false,
            popup_shown_at: 0,
            start_tick: crate::hover::now_ms(),
        }
    }

    fn note(&mut self, s: &str) {
        self.log.push(s.to_string());
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.hdi")
    }

    fn dict_dirs(&self) -> Vec<PathBuf> {
        let mut v = vec![self.dir.clone()];
        let d = self.dir.join("dicts");
        if d.exists() {
            v.push(d);
        }
        // Exactly the folders the .NET app looks in on this machine, so his
        // dictionaries are found where they already are.
        if let Some(appdata) = appdata_dir() {
            let hd = appdata.join("HoverDict");
            for sub in ["dicts", "packs"] {
                let p = hd.join(sub);
                if p.exists() {
                    v.push(p);
                }
            }
            let vl = appdata.join("VidLingoDictionaries");
            for sub in ["dicts", "packs"] {
                let p = vl.join(sub);
                if p.exists() {
                    v.push(p);
                }
            }
            if let Ok(t) = std::fs::read_to_string(hd.join("settings.json")) {
                for f in json_strings_after(&t, "DictFolders") {
                    if !f.trim().is_empty() {
                        v.push(PathBuf::from(f.trim()));
                    }
                }
            }
        }
        for p in read_extra() {
            if p.is_dir() {
                v.push(p);
            }
        }
        if let Ok(extra) = std::env::var("HOVERDICT_MDX_DIRS") {
            for p in extra.split(';') {
                if !p.trim().is_empty() {
                    v.push(PathBuf::from(p.trim()));
                }
            }
        }
        v
    }

    // Every file the index is built from: the folders above, the loose dictionary files
    // the .NET app reads straight out of the Downloads folder, and anything he added by hand.
    fn all_files(&self) -> Vec<PathBuf> {
        let mut files = dict_files(&self.dict_dirs());
        if let Some(profile) = profile_dir() {
            let dl = profile.join("Downloads");
            if let Ok(rd) = std::fs::read_dir(&dl) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_file() && is_dict_ext(&p) {
                        files.push(p);
                    }
                }
            }
        }
        for p in read_extra() {
            if p.is_file() {
                files.push(p);
            }
        }
        files.sort();
        files.dedup();
        files
    }

    // Build again from every file found now, off the message loop, and redraw when it lands.
    fn reindex(&mut self) {
        let files = self.all_files();
        if files.is_empty() {
            self.status = "no dictionaries found yet - use Add files or Add folder".into();
            self.start_scan();
            return;
        }
        self.building = true;
        self.status = format!("reading {} dictionary files...", files.len());
        let out = self.index_path();
        let h = self.hwnd.0 as usize;
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let r = build_index(&files, &out);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if let Ok(mut g) = BUILD.lock() {
                *g = Some((r.entries, r.files, ms));
            }
            unsafe {
                let _ = PostMessageW(HWND(h as *mut _), WM_INDEXED, WPARAM(0), LPARAM(0));
            }
        });
    }

    // Nothing found where the app expects it: walk his profile in the background and say
    // what turned up in the status line. The window is never held up by it.
    fn start_scan(&mut self) {
        if self.scanning || self.hwnd.is_invalid() {
            return;
        }
        self.scanning = true;
        self.status = "looking for dictionaries in your folders...".into();
        let h = self.hwnd.0 as usize;
        std::thread::spawn(move || {
            let found = scan_profile();
            if let Ok(mut g) = SCAN.lock() {
                *g = Some(found);
            }
            unsafe {
                let _ = PostMessageW(HWND(h as *mut _), WM_SCAN, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn open_index(&mut self) -> bool {
        let t0 = std::time::Instant::now();
        self.idx = Index::open(&self.index_path());
        self.t_open = t0.elapsed().as_secs_f64() * 1000.0;
        self.idx.is_some()
    }

    fn rebuild_index(&mut self) {
        let files = self.all_files();
        if files.is_empty() {
            self.status = "no dictionaries found yet - use Add files or Add folder".into();
            self.start_scan();
            return;
        }
        self.status = format!("building the index from {} files...", files.len());
        let out = self.index_path();
        let t0 = std::time::Instant::now();
        let r = build_index(&files, &out);
        self.t_build = t0.elapsed().as_secs_f64() * 1000.0;
        self.note(&format!(
            "index built: files {} entries {} bytes {} in {:.0} ms",
            r.files, r.entries, r.bytes, self.t_build
        ));
        for e in r.errors.iter() {
            self.note(&format!("dict error: {}", e));
        }
        self.status.clear();
        self.open_index();
    }

    // ---- search ----

    fn run_search(&mut self, width: i32) {
        let t0 = std::time::Instant::now();
        self.hits.clear();
        let q = self.query.trim().to_string();
        self.set_tab_title(&q);
        self.entry = None;
        self.scroll = 0;
        if q.is_empty() {
            self.welcome_page(width);
            self.t_search = 0.0;
            return;
        }
        if let Some(idx) = self.idx.as_ref() {
            let list = idx.prefix(&q, 10);
            self.entry = idx.exact(&q);
            if self.entry.is_none() {
                if let Some(first) = list.first() {
                    self.entry = Some(first.1.clone());
                }
            }
            let qk = crate::model::norm(&q);
            self.hits = list.into_iter().filter(|(h, _)| crate::model::norm(h) != qk).collect();
        }
        let n = self.hits.len() + if self.entry.is_some() { 1 } else { 0 };
        self.count_line = match n {
            0 => "no match".to_string(),
            1 => "1 match".to_string(),
            _ => format!("{} matches", n),
        };
        self.build_page(width);
        if let Some(e) = self.entry.clone() {
            store::note_lookup(&self.dir, &mut self.hist, &e.head);
        }
        self.t_search = t0.elapsed().as_secs_f64() * 1000.0;
    }

    // The page before anything is typed: what is loaded and how fast it opened.
    fn welcome_page(&mut self, width: i32) {
        self.set_tab_title("");
        let col = (width - PAD * 2).max(160);
        let t = &DARK;
        let n = self.idx.as_ref().map(|i| i.n).unwrap_or(0);
        let mut page: Vec<Para> = Vec::new();
        let (head, sub) = if self.building {
            ("Reading the dictionaries".to_string(), "the first run builds the index once".to_string())
        } else if n == 0 {
            ("No dictionary yet".to_string(), "put the .mdx files next to the program, or in a dicts subfolder".to_string())
        } else {
            (
                format!("{} entries", n),
                format!("index opened in {:.2} ms, read straight from disk", self.t_open),
            )
        };
        page.push(Para {
            runs: vec![Run { s: head, pt: 17.0, weight: 700, italic: false, color: t.head }],
            indent: 0,
            gap: 6,
            rtl: false,
            kind: Kind::Para,
        });
        page.push(Para {
            runs: vec![Run { s: sub, pt: 10.5, weight: 400, italic: false, color: t.dim }],
            indent: 0,
            gap: 3,
            rtl: false,
            kind: Kind::Para,
        });
        page.push(Para {
            runs: vec![Run {
                s: "Type to search. Rest the mouse on a word in any window to look it up here.".into(),
                pt: 11.5,
                weight: 400,
                italic: false,
                color: t.text,
            }],
            indent: 0,
            gap: 22,
            rtl: false,
            kind: Kind::Para,
        });
        self.page = page;
        self.page_h = measure(|p| self.measure_blocks(p, col));
        self.chips = measure(|p| self.chip_rects(p, width));
        self.count_line.clear();
    }

    // ---- history page ----

    fn open_history(&mut self, width: i32) {
        self.view = View::History;
        self.hist = store::load_history(&self.dir);
        self.hist_mem = store::memorised();
        self.hist_off = 0;
        self.count_line = format!("{} words", self.hist.len());
        self.layout_history(width);
    }

    fn layout_history(&mut self, width: i32) {
        let mut rows: Vec<(String, RECT, RECT)> = Vec::new();
        let mut y = self.page_top() + 52;
        let right = width - PAD;
        for h in self.hist.iter().skip(self.hist_off).take(80) {
            let r = RECT { left: PAD, top: y, right, bottom: y + 26 };
            let s = RECT { left: right - 30, top: y + 2, right: right - 4, bottom: y + 24 };
            rows.push((h.word.clone(), r, s));
            y += 26;
        }
        self.hist_rows = rows;
    }

    fn paint_history(&mut self, p: &mut Painter, w: i32, h: i32) {
        let t = &DARK;
        let right = w - PAD;
        let top = self.page_top() + 24;
        p.text_at("WORD", PAD, top, 9.5, 700, false, t.dim, false);
        p.text_at("LAST LOOKED UP", PAD + 300, top, 9.5, 700, false, t.dim, false);
        p.text_at("TIMES", PAD + 440, top, 9.5, 700, false, t.dim, false);
        p.text_at("MEMORISED", right - 92, top, 9.5, 700, false, t.dim, false);
        p.hline(PAD, right, top + 16, t.sep);
        if self.hist.is_empty() {
            p.text_at("nothing looked up yet", PAD, top + 34, 11.0, 400, true, t.dim, false);
            return;
        }
        let rows = self.hist_rows.clone();
        for (i, (word, r, s)) in rows.iter().enumerate() {
            let idx = self.hist_off + i;
            if idx >= self.hist.len() || r.bottom > h {
                break;
            }
            let item = &self.hist[idx];
            let rtl = crate::model::mostly_arabic(word);
            p.text_at(word, PAD, r.top + 4, 11.5, 400, false, t.text, rtl);
            p.text_at(&age_text(item.last), PAD + 300, r.top + 6, 10.0, 400, false, t.dim, false);
            p.text_at(&item.count.to_string(), PAD + 440, r.top + 6, 10.0, 400, false, t.dim, false);
            let on = self.hist_mem.contains(&word.to_lowercase());
            let star = if on { "\u{2605}" } else { "\u{2606}" };
            p.text_at(star, s.left + 4, r.top + 2, 13.0, 400, false, if on { t.pos } else { t.dim }, false);
        }
    }

    // One zoom value for the whole program, saved the moment it changes.
    fn set_zoom(&mut self, z: f32, hwnd: HWND) {
        let z = z.clamp(0.7, 2.4);
        if (z - self.settings.zoom).abs() < 0.001 {
            return;
        }
        self.settings.zoom = z;
        self.save_now();
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        if self.entry.is_some() {
            self.build_page(rc.right);
        }
        self.status = format!("text {}%", (z * 100.0).round() as i32);
        unsafe {
            InvalidateRect(hwnd, None, false);
        }
    }

    fn build_page(&mut self, width: i32) {
        let col = (width - PAD * 2).max(160);
        self.page = match self.entry.as_ref() {
            Some(e) => ui::page(e, usize::MAX, &DARK),
            None => Vec::new(),
        };
        // Zoom is the reader's own setting: it scales the entry text, never the chrome.
        let z = self.settings.zoom;
        if (z - 1.0).abs() > 0.001 {
            for item in self.page.iter_mut() {
                for r in item.runs.iter_mut() {
                    r.pt *= z;
                }
            }
        }
        self.page_h = measure(|p| self.measure_blocks(p, col));
        self.chips = measure(|p| self.chip_rects(p, width));
    }

    fn measure_blocks(&mut self, p: &mut Painter, col: i32) -> i32 {
        let mut y = 8;
        for item in self.page.iter() {
            y += item.gap;
            if item.kind == Kind::Rule {
                y += 12;
                continue;
            }
            if item.kind == Kind::Row {
                let mut h = 0;
                for r in item.runs.iter() {
                    let (_, hh) = p.measure_text(&r.s, r.pt, r.weight, r.italic);
                    if hh > h {
                        h = hh;
                    }
                }
                y += h.max(p.px(20.0 * self.settings.zoom));
                continue;
            }
            if item.kind == Kind::Pair {
                y += p.measure_pair(&item.runs, col - item.indent, 16);
                continue;
            }
            let mut h = 0;
            for r in item.runs.iter() {
                let hh = p.measure_para(r, col - item.indent, item.rtl);
                if hh > h {
                    h = hh;
                }
            }
            y += h;
        }
        y + 10
    }

    // ---- the shell: icon bar, tab bar, bookmark bar ----

    fn paint_shell(&mut self, p: &mut Painter, w: i32) {
        let t = &DARK;
        let narrow = w < 380;
        // menu bar
        p.fill(RECT { left: 0, top: 0, right: w, bottom: MENU_H }, t.card);
        self.menu_rects.clear();
        let mut mx = 8;
        for (i, (name, _)) in MENUS.iter().enumerate() {
            let (tw, th) = p.measure_text(name, 10.5, 400, false);
            let r = RECT { left: mx, top: 0, right: mx + tw + 18, bottom: MENU_H };
            if self.menu_open == Some(i) {
                p.fill(r, t.accent);
            }
            let fg = if self.menu_open == Some(i) { t.ui } else { t.text };
            p.text_at(name, r.left + 9, (MENU_H - th) / 2, 10.5, 400, false, fg, false);
            self.menu_rects.push(r);
            mx += tw + 18;
        }
        p.hline(0, w, MENU_H - 1, t.sep);

        // icon bar: flat buttons, drawn icons, the name only as a tooltip
        let iy = MENU_H;
        self.icon_rects.clear();
        self.icon_tips.clear();
        if self.icons_h > 0 {
            p.fill(RECT { left: 0, top: iy, right: w, bottom: iy + ICON_H }, t.bg);
            p.hline(0, w, iy + ICON_H - 1, t.sep);
            let saved = self
                .entry
                .as_ref()
                .map(|e| self.favs.iter().any(|f| f.word == e.head))
                .unwrap_or(false);
            let items: [(u16, &str, bool, i32); 11] = [
                (CMD_PAGE_SEARCH, "Dictionary", true, 42),
                (CMD_SAVE_WORD, if saved { "Saved" } else { "Save word" }, self.entry.is_some(), 42),
                (CMD_SPEAK, "Say the word", self.entry.is_some(), 42),
                (CMD_PAGE_FAV, "Favourites", true, 42),
                (CMD_PAGE_QUIZ, "Quiz", true, 42),
                (CMD_PAGE_HISTORY, "History", true, 42),
                (CMD_PAGE_DICTS, "Dictionaries and watched folders", true, 42),
                (CMD_PAGE_SETTINGS, "Settings", true, 42),
                (CMD_WEB, "Web lookup", true, 42),
                (CMD_SMALLER, "Smaller text", true, 44),
                (CMD_BIGGER, "Bigger text", true, 44),
            ];
            let mut x = 8;
            for (i, (id, tip, on, bw)) in items.iter().enumerate() {
                if i == 3 || i == 8 {
                    p.vline(x + 7, iy + 8, iy + ICON_H - 8, t.sep);
                    x += 15;
                }
                let r = RECT { left: x, top: iy + 6, right: x + bw, bottom: iy + 36 };
                let fg = if *on { t.text } else { t.dim };
                draw_icon(p, *id, r, fg);
                self.icon_rects.push((*id, r));
                self.icon_tips.push((*id, r, *tip));
                x += bw;
            }
            if !narrow {
                let hr = RECT { left: w - PAD - 30, top: iy + 6, right: w - PAD, bottom: iy + 36 };
                let (hw, hh) = p.measure_text("\u{2630}", 11.0, 400, false);
                p.text_at("\u{2630}", hr.left + (30 - hw) / 2, hr.top + ((hr.bottom - hr.top) - hh) / 2, 11.0, 400, false, t.text, false);
                self.icon_rects.push((CMD_MENU_ALL, hr));
            }
        }

        // search row, under the icon bar
        let sy = iy + self.icons_h;
        p.fill(RECT { left: 0, top: sy, right: w, bottom: sy + SEARCH_H }, t.bg);
        p.hline(0, w, sy + SEARCH_H - 1, t.sep);
        let field_w = (w - PAD * 2 - 44 - 92 - 104).max(120);
        let field = RECT { left: PAD, top: sy + 14, right: PAD + field_w, bottom: sy + 50 };
        p.fill(field, t.field);
        self.search_box = field;
        if self.offscreen || self.query.is_empty() {
            let (_, fh) = p.measure_text("Ag", 12.0, 400, false);
            let ty2 = field.top + (36 - fh) / 2;
            if self.query.is_empty() {
                p.text_at("search a word", field.left + 12, ty2, 12.0, 400, false, t.dim, false);
            } else {
                let q = self.query.clone();
                let rtl = crate::model::mostly_arabic(&q);
                p.text_at(&q, field.left + 12, ty2, 12.0, 400, false, t.text, rtl);
            }
        }
        if !narrow {
            let (_, ch) = p.measure_text("Ag", 9.5, 400, false);
            let c = self.count_line.clone();
            p.text_at(&c, field.right + 10, field.top + (36 - ch) / 2, 9.5, 400, false, t.dim, false);
        }
        let bx = w - PAD - 92;
        let clear = RECT { left: bx - 44, top: sy + 14, right: bx - 6, bottom: sy + 50 };
        p.fill(clear, t.card);
        let (xw, xh) = p.measure_text("\u{2715}", 11.0, 400, false);
        p.text_at("\u{2715}", clear.left + (38 - xw) / 2, clear.top + (36 - xh) / 2, 11.0, 400, false, t.dim, false);
        let sb = RECT { left: bx, top: sy + 14, right: w - PAD, bottom: sy + 50 };
        p.fill(sb, t.accent);
        let (sw, sh2) = p.measure_text("Search", 10.5, 700, false);
        p.text_at("Search", sb.left + (sb.right - sb.left - sw) / 2, sb.top + (36 - sh2) / 2, 10.5, 700, false, t.ui, false);

        // tab bar: only when a second tab exists, and not in a very narrow window
        let mut ty = sy + SEARCH_H;
        self.tab_rects.clear();
        self.closetab_rects.clear();
        self.newtab_rect = RECT::default();
        if self.tabs.len() > 1 && !narrow {
            p.fill(RECT { left: 0, top: ty, right: w, bottom: ty + TABS_H }, t.bg);
            let mut tx = PAD;
            for (i, tab) in self.tabs.clone().iter().enumerate() {
                let (tw, th) = p.measure_text(&tab.title, 10.5, 400, false);
                let bw = (tw + 34).min(200).max(96);
                let r = RECT { left: tx, top: ty + 3, right: tx + bw, bottom: ty + TABS_H };
                p.fill(r, if i == self.tab { t.card } else { t.bg });
                let fg = if i == self.tab { t.text } else { t.dim };
                p.text_at(&tab.title, r.left + 10, r.top + ((r.bottom - r.top) - th) / 2 - 1, 10.5, 400, false, fg, false);
                let (cw, chh) = p.measure_text("\u{2715}", 9.0, 400, false);
                let cr = RECT { left: r.right - 20, top: r.top + 4, right: r.right - 4, bottom: r.bottom - 4 };
                p.text_at("\u{2715}", cr.left + ((cr.right - cr.left) - cw) / 2, cr.top + ((cr.bottom - cr.top) - chh) / 2, 9.0, 400, false, t.dim, false);
                self.closetab_rects.push((i, cr));
                self.tab_rects.push((i, r));
                tx += bw + 3;
            }
            let nr = RECT { left: tx + 2, top: ty + 3, right: tx + 28, bottom: ty + TABS_H };
            p.fill(nr, t.bg);
            let (pw, ph) = p.measure_text("+", 12.0, 400, false);
            p.text_at("+", nr.left + (26 - pw) / 2, nr.top + ((nr.bottom - nr.top) - ph) / 2, 12.0, 400, false, t.dim, false);
            self.newtab_rect = nr;
            p.hline(0, w, ty + TABS_H - 1, t.sep);
            ty += TABS_H;
        }

        // the pinned bar: always the same height, the label and two buttons
        let by = ty;
        p.fill(RECT { left: 0, top: by, right: w, bottom: by + BOOK_H }, t.bg);
        let (lw, lh) = p.measure_text("Pinned:", 9.5, 700, false);
        p.text_at("Pinned:", PAD, by + (BOOK_H - lh) / 2, 9.5, 700, false, t.dim, false);
        self.book_rects.clear();
        let mut bxx = PAD + lw + 10;
        for label in self.pins.clone() {
            let short = cut(&label, 17);
            let (tw, th) = p.measure_text(&short, 9.5, 400, false);
            let bw = tw + 18;
            let r = RECT { left: bxx, top: by + 3, right: bxx + bw, bottom: by + BOOK_H - 3 };
            p.fill(r, t.card);
            p.text_at(&short, r.left + 9, r.top + ((r.bottom - r.top) - th) / 2, 9.5, 400, false, t.text, false);
            self.book_rects.push((label, r));
            bxx += bw + 4;
        }
        self.pin_btn.clear();
        for (id, label) in [(CMD_PIN_FOLDER, "+ pin a folder"), (CMD_PIN_RECENT, "recent \u{25be}")] {
            let (tw, th) = p.measure_text(label, 9.5, 400, false);
            let bw = tw + 18;
            let r = RECT { left: bxx, top: by + 3, right: bxx + bw, bottom: by + BOOK_H - 3 };
            p.fill(r, t.card);
            p.text_at(label, r.left + 9, r.top + ((r.bottom - r.top) - th) / 2, 9.5, 400, false, t.text, false);
            self.pin_btn.push((id, r));
            bxx += bw + 4;
        }
        p.hline(0, w, by + BOOK_H - 1, t.sep);
        self.shell = by + BOOK_H;

        // the open menu, over everything below it
        self.drop_rects.clear();
        if let Some(i) = self.menu_open {
            let items = MENUS[i].1;
            let mut dw = 0;
            for (_, label, _) in items.iter() {
                let (tw, _) = p.measure_text(label, 10.0, 400, false);
                dw = dw.max(tw);
            }
            dw += 40;
            let mut dy = MENU_H;
            let mut dh = 8;
            for (_, label, _) in items.iter() {
                dh += if label.is_empty() { 7 } else { 24 };
            }
            let dx = self.menu_rects.get(i).map(|r| r.left).unwrap_or(8);
            p.fill(RECT { left: dx, top: dy, right: dx + dw, bottom: dy + dh }, t.card);
            let mut iy2 = dy + 4;
            for (id, label, on) in items.iter() {
                if label.is_empty() {
                    p.hline(dx + 8, dx + dw - 8, iy2 + 3, t.sep);
                    iy2 += 7;
                    continue;
                }
                let r = RECT { left: dx, top: iy2, right: dx + dw, bottom: iy2 + 24 };
                let fg = if *on { t.text } else { t.dim };
                let (_, th) = p.measure_text(label, 10.0, 400, false);
                p.text_at(label, dx + 14, iy2 + (24 - th) / 2, 10.0, 400, false, fg, false);
                self.drop_rects.push((*id, r));
                iy2 += 24;
            }
        }
    }

    fn set_tab_title(&mut self, word: &str) {
        let title = tab_title(word);
        if let Some(t) = self.tabs.get_mut(self.tab) {
            t.title = title;
        }
    }

    fn close_tab_at(&mut self, i: usize, w: i32) {
        if self.tabs.len() <= 1 || i >= self.tabs.len() {
            return;
        }
        self.tab = i;
        self.close_tab(w);
    }

    fn switch_tab(&mut self, i: usize, w: i32) {
        if i == self.tab || i >= self.tabs.len() {
            return;
        }
        if let Some(cur) = self.tabs.get_mut(self.tab) {
            cur.query = self.query.clone();
            cur.view = self.view;
            cur.scroll = self.scroll;
        }
        self.tab = i;
        let t = self.tabs[i].clone();
        self.query = t.query.clone();
        self.view = t.view;
        self.scroll = t.scroll;
        unsafe {
            let q = crate::ui::wide(&self.query);
            SetWindowTextW(self.edit, PCWSTR(q.as_ptr()));
        }
        if self.view == View::History {
            self.open_history(w);
        } else if self.query.is_empty() {
            self.welcome_page(w);
        } else {
            self.run_search(w);
        }
    }

    fn new_tab(&mut self, w: i32) {
        if let Some(cur) = self.tabs.get_mut(self.tab) {
            cur.query = self.query.clone();
            cur.view = self.view;
            cur.scroll = self.scroll;
        }
        self.tabs.push(Tab { title: "Search".into(), query: String::new(), view: View::Search, scroll: 0 });
        let i = self.tabs.len() - 1;
        self.tab = i;
        self.query.clear();
        self.view = View::Search;
        self.scroll = 0;
        unsafe {
            SetWindowTextW(self.edit, w!(""));
        }
        self.welcome_page(w);
    }

    fn close_tab(&mut self, w: i32) {
        if self.tabs.len() <= 1 {
            return;
        }
        self.tabs.remove(self.tab);
        if self.tab >= self.tabs.len() {
            self.tab = self.tabs.len() - 1;
        }
        let t = self.tabs[self.tab].clone();
        self.query = t.query;
        self.view = t.view;
        self.scroll = t.scroll;
        unsafe {
            let q = crate::ui::wide(&self.query);
            SetWindowTextW(self.edit, PCWSTR(q.as_ptr()));
        }
        if self.query.is_empty() {
            self.welcome_page(w);
        } else {
            self.run_search(w);
        }
    }

    fn chip_rects(&mut self, p: &mut Painter, width: i32) -> Vec<(String, RECT)> {
        let mut out = Vec::new();
        let mut x = PAD;
        let right = width - PAD - 104;
        for (head, _) in self.hits.iter() {
            let (tw, th) = p.measure_text(head, 10.5, 400, false);
            let cw = tw + 22;
            if x + cw > right && x > PAD {
                break;
            }
            out.push((head.clone(), RECT { left: x, top: self.shell + 3, right: x + cw, bottom: self.shell + 25 }));
            x += cw + 6;
        }
        out
    }

    fn chips_h(&self) -> i32 {
        if self.chips.is_empty() {
            0
        } else {
            34
        }
    }

    fn page_top(&self) -> i32 {
        self.shell + if self.view == View::Search { 34 } else { 0 } + 10
    }

    // ---- painting ----

    fn paint(&mut self, hdc: HDC, w: i32, h: i32) {
        self.paint_body(hdc, w, h);
        // The Dictionaries page says where files can go: dropped files are read where they sit.
        if self.view == View::Dictionaries {
            let mut p = Painter::new(hdc);
            let t = &DARK;
            let r = RECT { left: PAD, top: h - 92, right: w - PAD, bottom: h - 48 };
            p.fill(r, t.field);
            p.hline(r.left, r.right, r.top, t.sep);
            p.hline(r.left, r.right, r.bottom - 1, t.sep);
            p.vline(r.left, r.top, r.bottom, t.sep);
            p.vline(r.right - 1, r.top, r.bottom, t.sep);
            let msg = "Drop dictionary files or a folder here";
            let (tw2, th2) = p.measure_text(msg, 10.0, 400, false);
            p.text_at(msg, r.left + ((r.right - r.left) - tw2) / 2, r.top + ((r.bottom - r.top) - th2) / 2, 10.0, 400, false, t.dim, false);
        }
        if let Some((tip, r)) = self.tip {
            let mut p = Painter::new(hdc);
            let (tw, th) = p.measure_text(tip, 9.0, 400, false);
            let bw = tw + 14;
            let bx = r.left.min(w - bw - 4).max(4);
            let by = r.bottom + 4;
            let b = RECT { left: bx, top: by, right: bx + bw, bottom: by + 22 };
            p.fill(b, DARK.card);
            p.hline(b.left, b.right, b.top, DARK.sep);
            p.hline(b.left, b.right, b.bottom - 1, DARK.sep);
            p.text_at(tip, bx + 7, by + (22 - th) / 2, 9.0, 400, false, DARK.text, false);
        }
    }

    fn paint_body(&mut self, hdc: HDC, w: i32, h: i32) {
        let t0 = std::time::Instant::now();
        let mut p = Painter::new(hdc);
        let t = &DARK;
        p.fill(RECT { left: 0, top: 0, right: w, bottom: h }, t.bg);
        let show_tabs = self.tabs.len() > 1 && w >= 380;
        self.icons_h = if w >= ICON_MIN_W { ICON_H } else { 0 };
        self.shell = MENU_H + self.icons_h + SEARCH_H + if show_tabs { TABS_H } else { 0 } + BOOK_H;
        self.paint_shell(&mut p, w);

        if self.view == View::Search {
            let chips = self.chip_rects(&mut p, w);
            self.chips = chips;
        } else {
            self.chips.clear();
        }

        for (label, r) in self.chips.clone() {
            p.fill(r, t.card);
            let (_, th) = p.measure_text(&label, 10.5, 400, false);
            let rtl = crate::model::mostly_arabic(&label);
            p.text_at(&label, r.left + 11, r.top + (r.bottom - r.top - th) / 2, 10.5, 400, false, t.text, rtl);
        }
        // The history switch and the two dictionary buttons, at the right end of the chip row.
        let hr = w - PAD;
        let hy = self.shell;
        self.hist_chip = RECT { left: hr - 92, top: hy, right: hr, bottom: hy + 26 };
        self.add_file_chip = RECT { left: hr - 92 - 8 - 104, top: hy, right: hr - 92 - 8, bottom: hy + 26 };
        self.add_dir_chip =
            RECT { left: hr - 92 - 8 - 104 - 8 - 116, top: hy, right: hr - 92 - 8 - 104 - 8, bottom: hy + 26 };
        let on_search = self.view == View::Search;
        let mut chips: Vec<(RECT, &str)> = Vec::new();
        if on_search {
            chips.push((self.hist_chip, "History"));
            chips.push((self.add_file_chip, "Add files..."));
            chips.push((self.add_dir_chip, "Add folder..."));
        } else {
            self.hist_chip = RECT::default();
            self.add_file_chip = RECT::default();
            self.add_dir_chip = RECT::default();
        }
        for (r, label) in chips {
            p.fill(r, t.card);
            let (lw, lh) = p.measure_text(label, 10.5, 400, false);
            p.text_at(label, r.left + ((r.right - r.left) - lw) / 2, r.top + (26 - lh) / 2, 10.5, 400, false, t.text, false);
        }
        let top = self.page_top();
        p.hline(PAD, w - PAD, top - 6, t.sep);

        // A word the check can read back: drawn here, read by the same reader the hover uses.
        if let Some((bx, by, ref txt)) = self.probe {
            p.text_at(txt, bx, by, 34.0, 600, false, t.text, false);
        }

        match self.view {
            View::History => {
                self.paint_history(&mut p, w, h);
                self.t_paint = t0.elapsed().as_secs_f64() * 1000.0;
                return;
            }
            View::Dictionaries | View::Settings | View::Favourites | View::Quiz => {
                self.paint_pages(&mut p, w, h);
                self.t_paint = t0.elapsed().as_secs_f64() * 1000.0;
                return;
            }
            _ => {}
        }

        let col = (w - PAD * 2).max(160);
        unsafe {
            let saved = SaveDC(hdc);
            let rgn = CreateRectRgn(0, top, w, h);
            SelectClipRgn(hdc, rgn);
            let _ = DeleteObject(rgn);
            let mut y = top - self.scroll;
            for item in self.page.clone() {
                y += item.gap;
                if item.kind == Kind::Rule {
                    p.hline(PAD, w - PAD, y, t.sep);
                    y += 11;
                    continue;
                }
                if item.kind == Kind::Row {
                    let (_, hh) = p.row(&item.runs, PAD + item.indent, y, 10);
                    y += hh.max(p.px(20.0));
                    continue;
                }
                if item.kind == Kind::Pair {
                    let hh = p.pair(&item.runs, PAD + item.indent, y, col - item.indent, 16);
                    y += hh;
                    continue;
                }
                let x = PAD + item.indent;
                let ww = col - item.indent;
                for r in item.runs.iter() {
                    let hh = p.para(r, x, y, ww, item.rtl);
                    y += hh;
                }
            }
            RestoreDC(hdc, saved);
        }

        if !self.status.is_empty() {
            let s = self.status.clone();
            p.text_at(&s, PAD, h - 30, 10.5, 400, true, t.dim, false);
        }

        if self.show_popup && self.offscreen {
            let r = self.popup_rect;
            self.paint_popup(hdc, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
        self.t_paint = t0.elapsed().as_secs_f64() * 1000.0;
    }

    fn paint_popup(&mut self, hdc: HDC, x: i32, y: i32, w: i32, h: i32) {
        let mut p = Painter::new(hdc);
        let t = &DARK;
        p.fill(RECT { left: x, top: y, right: x + w, bottom: y + h }, t.card);
        p.hline(x, x + w, y, t.sep);
        p.hline(x, x + w, y + h - 1, t.sep);
        p.vline(x, y, y + h, t.sep);
        p.vline(x + w - 1, y, y + h, t.sep);
        let mut cy = y + 8;
        let col = w - 24;
        for item in self.popup_page.clone() {
            cy += item.gap;
            if item.kind == Kind::Row {
                let (_, hh) = p.row(&item.runs, x + 12, cy, 10);
                cy += hh.max(p.px(18.0));
                continue;
            }
            if item.kind == Kind::Pair {
                let hh = p.pair(&item.runs, x + 12 + item.indent, cy, col - item.indent, 12);
                cy += hh;
                continue;
            }
            for run in item.runs.iter() {
                let hh = p.para(run, x + 12 + item.indent, cy, col - item.indent, item.rtl);
                cy += hh;
            }
        }
    }

    fn build_popup(&mut self, word: &str) {
        let t0 = std::time::Instant::now();
        let mut t_mark = t0;
        let mut entry = match self.idx.as_ref() {
            Some(i) => i.exact(word),
            None => None,
        }
        .unwrap_or(Entry {
            head: word.to_string(),
            phonetic: String::new(),
            head_ar: String::new(),
            senses: Vec::new(),
            sources: Vec::new(),
        });
        if entry.head.is_empty() {
            entry.head = word.to_string();
        }
        let t_lookup = t_mark.elapsed().as_secs_f64() * 1000.0;
        t_mark = std::time::Instant::now();
        self.popup_page = ui::page(&entry, 3, &DARK);
        // One zoom value for the whole program: the card follows it like the page does.
        let pz = self.settings.zoom;
        if (pz - 1.0).abs() > 0.001 {
            for item in self.popup_page.iter_mut() {
                for r in item.runs.iter_mut() {
                    r.pt *= pz;
                }
            }
        }
        let t_page = t_mark.elapsed().as_secs_f64() * 1000.0;
        t_mark = std::time::Instant::now();
        let col = self.popup_w - 24;
        let h = measure(|p| self.measure_popup(p, col));
        let t_meas = t_mark.elapsed().as_secs_f64() * 1000.0;
        self.popup_h = (h + 14).clamp(48, 460);
        self.popup_word = word.to_string();
        self.t_popup = t0.elapsed().as_secs_f64() * 1000.0;
        self.note(&format!(
            "popup parts: lookup {:.2} page {:.2} measure {:.2} ms",
            t_lookup, t_page, t_meas
        ));
    }

    fn measure_popup(&mut self, p: &mut Painter, col: i32) -> i32 {
        let mut y = 8;
        for item in self.popup_page.clone() {
            y += item.gap;
            if item.kind == Kind::Row {
                let mut h = 0;
                for r in item.runs.iter() {
                    let (_, hh) = p.measure_text(&r.s, r.pt, r.weight, r.italic);
                    if hh > h {
                        h = hh;
                    }
                }
                y += h.max(p.px(18.0));
                continue;
            }
            if item.kind == Kind::Pair {
                y += p.measure_pair(&item.runs, col - item.indent, 12);
                continue;
            }
            for run in item.runs.iter() {
                y += p.measure_para(&run, col - item.indent, item.rtl);
            }
        }
        y
    }

    // ---- dump ----

    fn dump(&mut self, path: &str) {
        let mut s = String::new();
        s.push_str(&format!("HoverDict {} ui check\n", crate::VERSION));
        s.push_str(&format!("query: {}\n", self.query));
        s.push_str(&format!("count line: {}\n", self.count_line));
        s.push_str(&format!("matches: {}\n", self.hits.len() + if self.entry.is_some() { 1 } else { 0 }));
        s.push_str(&format!("chips: {}\n", self.chips.len()));
        s.push_str(&format!("index entries: {}\n", self.idx.as_ref().map(|i| i.count()).unwrap_or(0)));
        s.push_str(&format!("page blocks: {}\n", self.page.len()));
        s.push_str(&format!("page height: {}\n", self.page_h));
        s.push_str(&format!("timing index open: {:.2} ms\n", self.t_open));
        s.push_str(&format!("timing index build: {:.0} ms\n", self.t_build));
        s.push_str(&format!("timing search + layout: {:.2} ms\n", self.t_search));
        s.push_str(&format!("timing paint: {:.2} ms\n", self.t_paint));
        s.push_str(&format!("timing launch to ready: {:.1} ms\n", self.t_ready));
        s.push_str(&format!("timing popup build: {:.2} ms\n", self.t_popup));
        s.push_str(&format!("popup word: {}\n", self.popup_word));
        s.push_str(&format!("popup height: {}\n", self.popup_h));
        if let Some(e) = self.entry.as_ref() {
            s.push_str(&format!(
                "entry: {} | phonetic {} | pos {} | senses {} | head_ar {}\n",
                e.head,
                e.phonetic,
                e.senses.first().map(|x| x.pos.clone()).unwrap_or_default(),
                e.senses.len(),
                e.head_ar
            ));
            for (i, sn) in e.senses.iter().take(10).enumerate() {
                s.push_str(&format!("  sense {} [{}] {}\n", i + 1, sn.pos, sn.text));
                for a in sn.ar.iter() {
                    s.push_str(&format!("    ar {}\n", a));
                }
                if !sn.example.is_empty() {
                    s.push_str(&format!("    ex {}\n", sn.example));
                }
            }
        }
        for b in self.page.iter() {
            let txt: Vec<String> = b.runs.iter().map(|r| r.s.clone()).collect();
            s.push_str(&format!("block indent={} rtl={} | {}\n", b.indent, b.rtl, txt.join(" ")));
        }
        for l in self.log.iter() {
            s.push_str(&format!("log: {}\n", l));
        }
        let _ = std::fs::write(path, s);
    }
}

// ---------------- window ----------------

static mut APP: *mut App = std::ptr::null_mut();

unsafe fn app() -> &'static mut App {
    &mut *APP
}

unsafe fn edit_text(h: HWND) -> String {
    let n = GetWindowTextLengthW(h);
    if n <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (n + 1) as usize];
    let got = GetWindowTextW(h, &mut buf);
    String::from_utf16_lossy(&buf[..got as usize])
}

// A drop, taken in place: the file or folder is registered where it sits and read from there.
fn take_drop(hwnd: HWND, hd: windows::Win32::UI::Shell::HDROP) {
    let a = unsafe { app() };
    let mut added = 0;
    let mut refused: Vec<String> = Vec::new();
    let n = unsafe { windows::Win32::UI::Shell::DragQueryFileW(hd, 0xFFFFFFFF, None) };
    for i in 0..n {
        let len = unsafe { windows::Win32::UI::Shell::DragQueryFileW(hd, i, None) };
        let mut buf = vec![0u16; (len + 1) as usize];
        unsafe {
            windows::Win32::UI::Shell::DragQueryFileW(hd, i, Some(&mut buf));
        }
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        if path.is_dir() || is_dict_ext(&path) {
            add_extra(&path);
            added += 1;
        } else {
            refused.push(path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default());
        }
    }
    unsafe {
        windows::Win32::UI::Shell::DragFinish(hd);
    }
    let was_building = a.building;
    if added > 0 {
        a.reindex();
        a.dict_rows.clear();
        a.dict_table();
    }
    let re = format!("building was {} before reindex, now {}", was_building, a.building);
    a.status = if refused.is_empty() {
        match added {
            0 => format!("nothing was dropped; {}", re),
            1 => format!("added 1 dictionary, read from where it sits; {}", re),
            k => format!("added {} dictionaries, read from where they sit; {}", k, re),
        }
    } else if added == 0 {
        format!(
            "{} is not a dictionary this build reads: use .mdx, .ifo, .dsl, .dz, .xdxf or .tsv",
            refused.join(", ")
        )
    } else {
        format!(
            "added {}, refused {}: use .mdx, .ifo, .dsl, .dz, .xdxf or .tsv; {}",
            added,
            refused.join(", "),
            re
        )
    };
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
}

// The search box takes drops too, and hands them to the window.
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DROPFILES {
        let parent = GetParent(hwnd).unwrap_or_default();
        let _ = PostMessageW(parent, WM_DROPFILES, wp, lp);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let a = app();
            a.hwnd = hwnd;
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let e = match CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                100,
                30,
                hwnd,
                None,
                hinst,
                None,
            ) {
                Ok(h) => h,
                Err(_) => return LRESULT(0),
            };
            a.edit = e;
            windows::Win32::UI::Shell::DragAcceptFiles(e, true);
            SetWindowLongPtrW(e, GWLP_WNDPROC, edit_proc as usize as isize);
            let f = CreateFontW(
                -20,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_TT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
                PCWSTR(crate::ui::wide("Segoe UI").as_ptr()),
            );
            SendMessageW(e, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
            SetFocus(e);
            LRESULT(0)
        }
        WM_SIZE => {
            let a = app();
            let w = (lp.0 & 0xFFFF) as i32;
            if a.view == View::History {
                a.layout_history(w);
            }
            let field_w = (w - PAD * 2 - 44 - 92 - 104).max(120);
            SetWindowPos(a.edit, None, PAD + 8, MENU_H + a.icons_h + 20, field_w - 16, 28, SWP_NOZORDER);
            InvalidateRect(hwnd, None, true);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let a = app();
            a.offscreen = false;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            a.paint(hdc, rc.right, rc.bottom);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let hdc = HDC(wp.0 as *mut std::ffi::c_void);
            let t = &DARK;
            SetTextColor(hdc, t.text);
            SetBkColor(hdc, t.field);
            let b = CreateSolidBrush(t.field);
            LRESULT(b.0 as isize)
        }
        WM_COMMAND => {
            let code = ((wp.0 >> 16) & 0xFFFF) as u32;
            if code == 0 {
                let id = (wp.0 & 0xFFFF) as u16;
                let a = app();
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                do_command(a, hwnd, id, rc.right);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if code == EN_CHANGE {
                let a = app();
                a.view = View::Search;
                a.query = edit_text(a.edit);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                a.run_search(rc.right);
                InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wp.0 as u16;
            let a = app();
            if vk == VK_ESCAPE.0 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
            } else if vk == VK_F9.0 {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                if a.view == View::History {
                    a.view = View::Search;
                    a.run_search(rc.right);
                } else {
                    a.open_history(rc.right);
                }
                InvalidateRect(hwnd, None, false);
            } else if vk == VK_RETURN.0 {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                a.run_search(rc.right);
                InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let d = ((wp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            if (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 {
                a.set_zoom(a.settings.zoom + if d > 0 { 0.1 } else { -0.1 }, hwnd);
                return LRESULT(0);
            }
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let vis = rc.bottom - a.page_top();
            let max = (a.page_h - vis).max(0);
            a.scroll = (a.scroll - d / 120 * 70).clamp(0, max);
            InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            if a.show_popup && a.settings.panel != 2 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
                a.last_hover.clear();
            }
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let w = rc.right;
            // the menu bar and its open dropdown come first
            let mut title_hit: Option<usize> = None;
            for (i, r) in a.menu_rects.clone().iter().enumerate() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    title_hit = Some(i);
                }
            }
            if let Some(i) = title_hit {
                a.menu_open = if a.menu_open == Some(i) { None } else { Some(i) };
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut item_hit: Option<u16> = None;
            for (id, r) in a.drop_rects.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    item_hit = Some(id);
                }
            }
            if let Some(id) = item_hit {
                a.menu_open = None;
                do_command(a, hwnd, id, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if a.menu_open.is_some() {
                a.menu_open = None;
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            // the shell next: icon bar, tabs, new tab, close tab
            let mut hit: Option<u16> = None;
            for (id, r) in a.icon_rects.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    hit = Some(id);
                }
            }
            if let Some(id) = hit {
                do_command(a, hwnd, id, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut cross: Option<usize> = None;
            for (i, cr) in a.closetab_rects.clone() {
                if x >= cr.left && x <= cr.right && y >= cr.top && y <= cr.bottom {
                    cross = Some(i);
                }
            }
            if let Some(i) = cross {
                a.close_tab_at(i, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut pin_hit: Option<u16> = None;
            for (id, r) in a.pin_btn.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    pin_hit = Some(id);
                }
            }
            if let Some(id) = pin_hit {
                do_command(a, hwnd, id, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let nr = a.newtab_rect;
            if x >= nr.left && x <= nr.right && y >= nr.top && y <= nr.bottom {
                a.new_tab(w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut tab_hit: Option<usize> = None;
            for (i, r) in a.tab_rects.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    tab_hit = Some(i);
                }
            }
            if let Some(i) = tab_hit {
                a.switch_tab(i, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let ad = a.add_dir_chip;
            if x >= ad.left && x <= ad.right && y >= ad.top && y <= ad.bottom {
                if let Some(folder) = pick_folder(hwnd) {
                    add_extra(&folder);
                    a.reindex();
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let af = a.add_file_chip;
            if x >= af.left && x <= af.right && y >= af.top && y <= af.bottom {
                let picks = pick_files(hwnd);
                if !picks.is_empty() {
                    for f in picks.iter() {
                        add_extra(f);
                    }
                    a.reindex();
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let hc = a.hist_chip;
            if x >= hc.left && x <= hc.right && y >= hc.top && y <= hc.bottom {
                if a.view == View::History {
                    a.view = View::Search;
                    a.run_search(w);
                } else {
                    a.open_history(w);
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if a.view == View::History {
                let mut hit: Option<(usize, bool)> = None;
                for (i, (_, r, s)) in a.hist_rows.iter().enumerate() {
                    if x >= s.left && x <= s.right && y >= s.top && y <= s.bottom {
                        hit = Some((i, true));
                    } else if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        hit = Some((i, false));
                    }
                }
                if let Some((i, star)) = hit {
                    let idx = a.hist_off + i;
                    if idx < a.hist.len() {
                        let word = a.hist[idx].word.clone();
                        if star {
                            let on = a.hist_mem.contains(&word.to_lowercase());
                            let _ = store::set_state(&word, if on { "" } else { "tolearn" });
                            if on {
                                a.hist_mem.remove(&word.to_lowercase());
                            } else {
                                a.hist_mem.insert(word.to_lowercase());
                            }
                        } else {
                            a.query = word;
                            a.view = View::Search;
                            SetWindowTextW(a.edit, PCWSTR(crate::ui::wide(&a.query).as_ptr()));
                            a.run_search(w);
                            SetFocus(a.edit);
                        }
                    }
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if matches!(a.view, View::Dictionaries | View::Settings | View::Favourites | View::Quiz) {
                let mut bhit: Option<u16> = None;
                for (id, r) in a.page_btn.clone() {
                    if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        bhit = Some(id);
                    }
                }
                if let Some(id) = bhit {
                    page_button(a, hwnd, id, w);
                    InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                let mut rhit: Option<usize> = None;
                for (i, r) in a.page_row.clone() {
                    if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        rhit = Some(i);
                    }
                }
                if let Some(i) = rhit {
                    page_row_click(a, hwnd, i, w);
                    InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let bx = w - PAD - 92;
            if x >= bx - 44 && x <= bx - 6 && y >= MENU_H + a.icons_h + 14 && y <= MENU_H + a.icons_h + 50 {
                a.query.clear();
                SetWindowTextW(a.edit, w!(""));
                a.run_search(w);
                SetFocus(a.edit);
            } else if x >= bx && y >= MENU_H + a.icons_h + 14 && y <= MENU_H + a.icons_h + 50 {
                a.run_search(w);
            } else {
                let mut picked: Option<String> = None;
                for (label, r) in a.chips.iter() {
                    if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        picked = Some(label.clone());
                    }
                }
                if let Some(label) = picked {
                    a.query = label;
                    SetWindowTextW(a.edit, PCWSTR(crate::ui::wide(&a.query).as_ptr()));
                    a.run_search(w);
                }
            }
            InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DROPFILES => {
            take_drop(hwnd, windows::Win32::UI::Shell::HDROP(wp.0 as *mut std::ffi::c_void));
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            let mut hit: Option<(u16, RECT, &'static str)> = None;
            for (id, r, tip) in a.icon_tips.iter() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    hit = Some((*id, *r, *tip));
                }
            }
            let now = crate::hover::now_ms();
            if a.hover_icon != hit.map(|h| h.0) {
                a.hover_icon = hit.map(|h| h.0);
                a.hover_since = now;
                a.tip = None;
                InvalidateRect(hwnd, None, false);
            } else if let Some((_, r, tip)) = hit {
                if a.tip.is_none() && now - a.hover_since > 500 {
                    a.tip = Some((tip, r));
                    InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            hover_tick();
            LRESULT(0)
        }
        WM_SCAN => {
            let a = app();
            a.scanning = false;
            let found = SCAN.lock().ok().and_then(|mut g| g.take()).unwrap_or_default();
            if found.is_empty() {
                a.status = "no dictionaries found - use Add files or Add folder".into();
            } else {
                for f in found.iter() {
                    add_extra(f);
                }
                a.status = format!("found {} dictionaries in your folders", found.len());
                a.note(&format!("profile scan: {} files", found.len()));
                a.reindex();
            }
            InvalidateRect(a.hwnd, None, false);
            LRESULT(0)
        }
        WM_INDEXED => {
            let a = app();
            let info = BUILD.lock().ok().and_then(|mut g| g.take());
            a.building = false;
            a.status.clear();
            if let Some((entries, files, ms)) = info {
                a.note(&format!("index built: files {} entries {} in {:.0} ms", files, entries, ms));
                if entries == 0 {
                    a.start_scan();
                }
            }
            let t0 = std::time::Instant::now();
            a.open_index();
            a.t_open = t0.elapsed().as_secs_f64() * 1000.0;
            let mut rc = RECT::default();
            let _ = GetClientRect(a.hwnd, &mut rc);
            let w = rc.right - rc.left;
            if a.query.is_empty() {
                a.welcome_page(w);
            } else {
                a.run_search(w);
            }
            InvalidateRect(a.hwnd, None, false);
            LRESULT(0)
        }
        WM_HOVER => {
            let word = String::from_raw_parts(lp.0 as *mut u8, wp.0, wp.0);
            let a = app();
            a.hover_busy = false;
            if let Ok(mut log) = crate::hover::OCRLOG.lock() {
                for l in log.iter() {
                    a.note(l);
                }
                log.clear();
            }
            if !word.is_empty() && word != a.last_hover {
                a.last_hover = word.clone();
                let t0 = std::time::Instant::now();
                if a.popup.is_invalid() {
                    a.popup = unsafe { make_popup(a.hwnd) };
                }
                // The box is on screen the moment the dwell ends: nothing is measured
                // or looked up before it appears, so no work sits in front of it.
                let (cx, cy) = crate::hover::cursor();
                let pw = a.popup_w;
                let mut ph = 96;
                let mut px = cx + 18;
                let mut py = cy + 22;
                let mon_w = GetSystemMetrics(SM_CXSCREEN);
                let mon_h = GetSystemMetrics(SM_CYSCREEN);
                if px + pw > mon_w {
                    px = cx - pw - 18;
                }
                if py + ph > mon_h {
                    py = cy - ph - 18;
                }
                SetWindowPos(a.popup, HWND_TOPMOST, px, py, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                InvalidateRect(a.popup, None, true);
                a.popup_shown_at = crate::hover::now_ms();
                let shown = t0.elapsed().as_secs_f64() * 1000.0;
                // Then the page, and the box grows to fit it.
                a.build_popup(&word);
                ph = a.popup_h;
                if py + ph > mon_h {
                    py = cy - ph - 18;
                }
                SetWindowPos(a.popup, HWND_TOPMOST, px, py, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                InvalidateRect(a.popup, None, true);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                a.note(&format!(
                    "hover: {} popup shown at {:.2} ms, filled at {:.2} ms",
                    word, shown, ms
                ));
                a.t_popup = ms;
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let a = app();
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            a.paint_popup(hdc, 0, 0, rc.right, rc.bottom);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn make_popup(parent: HWND) -> HWND {
    let hinst = GetModuleHandleW(None).unwrap_or_default();
    CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("HoverDictPopup"),
        w!(""),
        WS_POPUP,
        0,
        0,
        420,
        200,
        parent,
        None,
        hinst,
        None,
    )
    .unwrap_or_default()
}

fn hover_tick() {
    unsafe {
        let a = app();
        if !a.hover_on || a.hover_busy {
            return;
        }
        let (x, y) = crate::hover::cursor();
        let now = crate::hover::now_ms();
        if (x - a.dwell_pt.0).abs() > 4 || (y - a.dwell_pt.1).abs() > 4 {
            a.dwell_pt = (x, y);
            a.dwell_start = now;
            if a.show_popup && a.settings.panel == 0 && now - a.popup_shown_at > 400 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
                a.last_hover.clear();
            }
            return;
        }
        if a.dwell_start == 0 {
            a.dwell_start = now;
            return;
        }
        if now - a.dwell_start < a.settings.dwell_ms {
            return;
        }
        a.hover_busy = true;
        let hwnd_raw = a.hwnd.0 as isize;
        let ocr_on = a.settings.ocr;
        let avoid = a.popup_rect;
        let lang = LANGS[a.settings.lang as usize % 7].to_string();
        std::thread::spawn(move || {
            let mut word = crate::hover::word_at(x, y).unwrap_or_default();
            if word.is_empty() && ocr_on {
                // Nothing exposes the word, so the reader gets it off the screen. It runs
                // on its own thread, warm, and posts the word back when it has it.
                let tag = match lang.as_str() {
                    "Arabic" => "ar",
                    "English" => "en-US",
                    "French" => "fr",
                    "Spanish" => "es",
                    "German" => "de",
                    "Turkish" => "tr",
                    "Russian" => "ru",
                    _ => "en-US",
                };
                crate::ocr::request(hwnd_raw, x, y, avoid, &[tag.to_string(), "en-US".to_string(), "ar".to_string()]);
                return;
            }
            let b = word.into_bytes();
            let n = b.len();
            let ptr = Box::into_raw(b.into_boxed_slice()) as *mut u8;
            unsafe {
                PostMessageW(HWND(hwnd_raw as *mut std::ffi::c_void), WM_HOVER, WPARAM(n), LPARAM(ptr as isize));
            }
        });
    }
}

// ---------------- run ----------------

// ---- what the menu and the icon bar do ----
// ---- the list pages: Dictionaries, Settings, Favourites, Quiz ----

pub fn tab_title(word: &str) -> String {
    let w = word.trim();
    if w.is_empty() {
        "Search".to_string()
    } else {
        cut(w, 15)
    }
}

pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(n).collect();
        out.push('\u{2026}');
        out
    }
}

#[derive(Clone)]
pub struct Fav {
    pub word: String,
    pub meaning: String,
    pub saved: String,
}

#[derive(Clone, Default)]
pub struct Quiz {
    pub q: String,
    pub opts: Vec<String>,
    pub answer: usize,
    pub meaning: String,
    pub score: i32,
    pub asked: i32,
    pub picked: Option<usize>,
}

const PBTN_H: i32 = 26;

pub const TRIGGERS: [&str; 4] = ["Hold Ctrl", "Hold Alt", "Hold Shift", "Hover only"];
pub const LANGS: [&str; 7] = ["Arabic", "English", "French", "Spanish", "German", "Turkish", "Russian"];
pub const PANELS: [&str; 3] = ["auto", "click", "pin"];
pub const THEMES: [&str; 4] = ["Dark", "Light", "Verbace-like", "Custom colours"];
pub const FONTS: [&str; 4] = ["Segoe UI", "Tahoma", "Arial", "Times New Roman"];
pub const SIZES: [&str; 4] = ["75", "100", "125", "150"];
pub const DELAYS: [&str; 4] = ["250", "450", "700", "1000"];
pub const VOICES: [&str; 3] = ["System default", "Microsoft David", "Microsoft Zira"];
pub const COLOURS: [&str; 3] = ["Theme colour", "White", "Black"];

// A word list line in rust-dicts.txt, dropped when a dictionary is removed.
pub fn remove_extra(folder: &str) -> bool {
    let f = match crate::app::dictpaths::extra_list_path() {
        Some(f) => f,
        None => return false,
    };
    let t = match std::fs::read_to_string(&f) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let keep: Vec<String> = t.lines().filter(|l| !l.trim().eq_ignore_ascii_case(folder)).map(|l| l.to_string()).collect();
    if keep.len() == t.lines().count() {
        return false;
    }
    let mut out = String::new();
    for l in keep {
        out.push_str(&l);
        out.push('\n');
    }
    let _ = std::fs::write(&f, out);
    true
}

pub fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs / 86400);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl App {
    fn fit(&mut self, p: &mut Painter, s: &str, pt: f32, maxw: i32) -> String {
        if p.measure_text(s, pt, 400, false).0 <= maxw {
            return s.to_string();
        }
        let mut out = String::new();
        for ch in s.chars() {
            let test = format!("{}\u{2026}", out);
            if p.measure_text(&test, pt, 400, false).0 > maxw {
                break;
            }
            out.push(ch);
        }
        out.push('\u{2026}');
        out
    }

    fn page_title(&mut self, p: &mut Painter, y: i32, title: &str, sub: &str) -> i32 {
        let t = &DARK;
        let (tw, th) = p.measure_text(title, 15.0, 700, false);
        p.text_at(title, PAD, y, 15.0, 700, false, t.text, false);
        if !sub.is_empty() {
            p.text_at(sub, PAD + tw + 12, y + th - 13, 9.5, 400, false, t.dim, false);
        }
        y + th + 10
    }

    fn table(
        &mut self,
        p: &mut Painter,
        w: i32,
        y0: i32,
        cols: &[(&str, i32)],
        rows: &[Vec<String>],
        sel: Option<usize>,
    ) -> i32 {
        let t = &DARK;
        let mut y = y0;
        p.fill(RECT { left: 0, top: y, right: w, bottom: y + 22 }, t.card);
        let mut x = PAD;
        for (name, cw) in cols.iter() {
            let (_, hh) = p.measure_text(name, 9.5, 700, false);
            p.text_at(name, x + 8, y + (22 - hh) / 2, 9.5, 700, false, t.dim, false);
            x += *cw;
        }
        y += 22;
        for (i, row) in rows.iter().enumerate() {
            let r = RECT { left: 0, top: y, right: w, bottom: y + 24 };
            if sel == Some(i) {
                p.fill(r, t.card);
            }
            let mut x = PAD;
            for (c, cell) in row.iter().enumerate() {
                let cw = cols.get(c).map(|v| v.1).unwrap_or(120);
                let (_, hh) = p.measure_text(cell, 10.0, 400, false);
                let rtl = crate::model::mostly_arabic(cell);
                let fg = if c == 0 { t.text } else { t.dim };
                p.text_at(cell, x + 8, y + (24 - hh) / 2, 10.0, 400, false, fg, rtl);
                x += cw;
            }
            p.hline(0, w, y + 23, t.sep);
            self.page_row.push((i, r));
            y += 24;
        }
        y + 4
    }

    fn buttons(&mut self, p: &mut Painter, y: i32, items: &[(u16, &str, bool)]) -> i32 {
        let t = &DARK;
        let mut x = PAD;
        for (id, label, on) in items.iter() {
            let (tw, th) = p.measure_text(label, 10.0, 400, false);
            let bw = tw + 24;
            let r = RECT { left: x, top: y, right: x + bw, bottom: y + PBTN_H };
            p.fill(r, if *on { t.card } else { t.bg });
            let fg = if *on { t.text } else { t.dim };
            p.text_at(label, r.left + 12, r.top + (PBTN_H - th) / 2, 10.0, 400, false, fg, false);
            if *on {
                self.page_btn.push((*id, r));
            }
            x += bw + 6;
        }
        y + PBTN_H + 8
    }

    fn hint(&mut self, p: &mut Painter, w: i32, y: i32, text: &str) -> i32 {
        let t = &DARK;
        let run = Run { s: text.to_string(), pt: 9.5, weight: 400, italic: false, color: t.dim };
        p.para(&run, PAD, y, (w - PAD * 2).max(200), false)
    }

    fn dict_paths(&self) -> Vec<PathBuf> {
        self.all_files()
    }

    fn dict_table(&mut self) {
        let mut rows = Vec::new();
        for f in self.all_files() {
            let name = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let mut ext = f.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "dz" {
                ext = "dz".to_string();
            }
            let kind = match ext.as_str() {
                "mdx" => "MDict",
                "dsl" => "Lingvo DSL",
                "dz" => "Lingvo DSL",
                "ifo" => "StarDict",
                "xdxf" => "XDXF",
                "tsv" => "TSV",
                "csv" => "CSV",
                "json" => "JSON",
                "txt" => "Text",
                _ => "Other",
            }
            .to_string();
            let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
            let human = if size >= 1024 * 1024 {
                format!("{:.1} MB", size as f64 / 1048576.0)
            } else {
                format!("{} KB", (size / 1024).max(1))
            };
            let folder = f.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            rows.push((name, kind, human, folder));
        }
        self.dict_rows = rows;
    }

    fn settings_rows(&self) -> Vec<(String, String, Vec<String>)> {
        let s = &self.settings;
        let onoff = |b: bool| vec![if b { "On".to_string() } else { "Off".to_string() }];
        let opts = |list: &[&str]| list.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        vec![
            ("Hover lookup enabled".to_string(), if s.hover { "On" } else { "Off" }.to_string(), onoff(s.hover)),
            ("Trigger key".to_string(), TRIGGERS[s.trigger as usize % 4].to_string(), opts(&TRIGGERS)),
            ("Translate to".to_string(), LANGS[s.lang as usize % 7].to_string(), opts(&LANGS)),
            ("Hover delay".to_string(), format!("{} ms", s.dwell_ms), opts(&DELAYS)),
            ("Hover panel".to_string(), PANELS[s.panel as usize % 3].to_string(), opts(&PANELS)),
            ("Use online sources too (optional extras, needs internet)".to_string(), if s.use_online { "On" } else { "Off" }.to_string(), onoff(s.use_online)),
            ("Online: also translate definitions and example sentences into the target language".to_string(), if !s.use_online { "needs online sources".to_string() } else if s.online_defs { "On".to_string() } else { "Off".to_string() }, onoff(s.online_defs)),
            ("Pronounce the word when I search".to_string(), if s.pronounce_auto { "On" } else { "Off" }.to_string(), onoff(s.pronounce_auto)),
            ("Popup font".to_string(), s.popup_font.clone(), opts(&FONTS)),
            ("Popup text size %".to_string(), format!("{}", s.popup_size), opts(&SIZES)),
            ("Popup text colour".to_string(), COLOURS[s.popup_color as usize % 3].to_string(), opts(&COLOURS)),
            ("Compact popup: meaning only".to_string(), if s.compact_popup { "On" } else { "Off" }.to_string(), onoff(s.compact_popup)),
            ("Compact window (Ctrl+M)".to_string(), if s.compact_window { "On" } else { "Off" }.to_string(), onoff(s.compact_window)),

            ("Read words from the screen (OCR)".to_string(), if s.ocr { "On" } else { "Off" }.to_string(), onoff(s.ocr)),
            ("Start with Windows".to_string(), if s.start_windows { "On" } else { "Off" }.to_string(), onoff(s.start_windows)),
            ("Theme".to_string(), THEMES[s.theme as usize % 4].to_string(), opts(&THEMES)),
            ("Voice (Windows)".to_string(), VOICES[s.voice as usize % 3].to_string(), opts(&VOICES)),
            ("Speech speed".to_string(), format!("{}", s.speech_rate), opts(&["-2", "-1", "0", "1", "2"])),
            ("Audio folder".to_string(), if s.audio_dir.is_empty() { "(none)".to_string() } else { s.audio_dir.clone() }, Vec::new()),
            ("External TTS command".to_string(), if s.tts_cmd.is_empty() { "(none)".to_string() } else { s.tts_cmd.clone() }, Vec::new()),
        ]
    }

    fn apply_setting(&mut self, i: usize) {
        let s = &mut self.settings;
        let cycle = |v: u8, n: usize| -> u8 { ((v as usize + 1) % n) as u8 };
        match i {
            0 => s.hover = !s.hover,
            1 => s.trigger = cycle(s.trigger, 4),
            2 => s.lang = cycle(s.lang, 7),
            3 => {
                let cur = DELAYS.iter().position(|x| x.parse::<i64>().map(|v| v == s.dwell_ms).unwrap_or(false)).unwrap_or(1);
                let next = (cur + 1) % DELAYS.len();
                s.dwell_ms = DELAYS[next].parse().unwrap_or(450);
            }
            4 => s.panel = cycle(s.panel, 3),
            5 => s.use_online = !s.use_online,
            6 => {
                if s.use_online {
                    s.online_defs = !s.online_defs;
                }
            }
            7 => s.pronounce_auto = !s.pronounce_auto,
            8 => {
                let cur = FONTS.iter().position(|x| *x == s.popup_font).unwrap_or(0);
                s.popup_font = FONTS[(cur + 1) % FONTS.len()].to_string();
            }
            9 => {
                let cur = SIZES.iter().position(|x| x.parse::<i32>().map(|v| v == s.popup_size).unwrap_or(false)).unwrap_or(1);
                s.popup_size = SIZES[(cur + 1) % SIZES.len()].parse().unwrap_or(100);
            }
            10 => s.popup_color = cycle(s.popup_color, 3),
            11 => s.compact_popup = !s.compact_popup,
            12 => s.compact_window = !s.compact_window,
            13 => s.ocr = !s.ocr,
            14 => s.start_windows = !s.start_windows,
            15 => s.theme = cycle(s.theme, 4),
            16 => s.voice = cycle(s.voice, 3),
            17 => {
                s.speech_rate += 1;
                if s.speech_rate > 2 {
                    s.speech_rate = -2;
                }
            }
            18 => {
                s.audio_dir.clear();
            }
            19 => {
                s.tts_cmd.clear();
            }
            _ => {}
        }
        self.save_now();
    }

    fn save_now(&mut self) {
        self.settings.pins = self.pins.clone();
        store::save_settings(&self.dir, &self.settings);
    }

    fn save_current(&mut self) -> bool {
        let e = match self.entry.clone() {
            Some(e) => e,
            None => {
                self.status = "nothing to save: search a word first".to_string();
                return false;
            }
        };
        if self.favs.iter().any(|f| f.word.eq_ignore_ascii_case(&e.head)) {
            self.status = format!("{} is already in the favourites", e.head);
            return false;
        }
        let meaning = e.senses.first().map(|x| x.text.clone()).unwrap_or_default();
        self.favs.insert(0, Fav { word: e.head.clone(), meaning, saved: stamp() });
        store::save_favs(&self.dir, &self.favs);
        self.status = format!("saved {}", e.head);
        true
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    fn new_question(&mut self) {
        let mut pool: Vec<(String, String)> = Vec::new();
        for f in self.favs.iter() {
            if !f.meaning.is_empty() {
                pool.push((f.word.clone(), f.meaning.clone()));
            }
        }
        if pool.len() < 4 {
            let extra: Vec<(String, String)> = match self.idx.as_ref() {
                Some(idx) => idx
                    .prefix("", 60)
                    .into_iter()
                    .filter_map(|(h, e)| e.senses.first().map(|x| (h, x.text.clone())))
                    .filter(|(_, t)| !t.is_empty())
                    .collect(),
                None => Vec::new(),
            };
            for x in extra {
                if pool.len() >= 24 {
                    break;
                }
                if !pool.iter().any(|y| y.0.eq_ignore_ascii_case(&x.0)) {
                    pool.push(x);
                }
            }
        }
        if pool.len() < 4 {
            self.quiz = Quiz::default();
            return;
        }
        let mut seed = self.next_rand() as usize;
        if seed == 0 {
            seed = 1;
        }
        let pick = seed % pool.len();
        let mut others: Vec<usize> = (0..pool.len()).filter(|i| *i != pick).collect();
        for i in (1..others.len()).rev() {
            let j = (seed / (i + 3)) % (i + 1);
            others.swap(i, j);
        }
        let mut opts: Vec<String> = vec![cut(&pool[pick].1, 110)];
        for k in 0..3 {
            if let Some(ix) = others.get(k) {
                opts.push(cut(&pool[*ix].1, 110));
            }
        }
        let rot = seed % opts.len();
        opts.rotate_left(rot);
        let answer = (opts.len() - rot) % opts.len();
        let score = self.quiz.score;
        let asked = self.quiz.asked;
        self.quiz = Quiz {
            q: pool[pick].0.clone(),
            opts,
            answer,
            meaning: pool[pick].1.clone(),
            score,
            asked,
            picked: None,
        };
    }

    fn paint_pages(&mut self, p: &mut Painter, w: i32, h: i32) {
        self.page_btn.clear();
        self.page_row.clear();
        let t = &DARK;
        let mut y = self.page_top() + 6;
        match self.view {
            View::Dictionaries => {
                if self.dict_rows.is_empty() {
                    self.dict_table();
                }
                let n = self.idx.as_ref().map(|i| i.n).unwrap_or(0);
                let sub = format!("{} files, {} entries", self.dict_rows.len(), n);
                y = self.page_title(p, y, "Dictionaries", &sub);
                let folder_w = (w - PAD * 2 - 510).max(120);
                let cols = [("File", 320), ("Type", 100), ("Size", 90), ("Folder", folder_w)];
                let src = self.dict_rows.clone();
                let mut rows: Vec<Vec<String>> = Vec::new();
                for r in src.iter() {
                    rows.push(vec![
                        self.fit(p, &r.0, 10.0, 300),
                        self.fit(p, &r.1, 10.0, 84),
                        self.fit(p, &r.2, 10.0, 74),
                        self.fit(p, &r.3, 10.0, folder_w - 16),
                    ]);
                }
                y = self.table(p, w, y, &cols, &rows, self.dict_sel);
                y += 6;
                let has_sel = self.dict_sel.is_some();
                y = self.buttons(
                    p,
                    y,
                    &[
                        (CMD_PACKS, "Pack manager...", false),
                        (CMD_ADD_FOLDER, "Choose folder...", true),
                        (CMD_ADD_FILES, "Add dictionary...", true),
                        (CMD_REMOVE_DICT, "Remove selected", has_sel),
                        (CMD_OPEN_DICT_DIR, "Open folder", true),
                        (CMD_RELOAD_DICTS, "Reload", true),
                    ],
                );
                let hint = "Supported formats: Lingvo DSL (.dsl, .dsl.dz), .tsv, .txt, .csv, .json, StarDict (.ifo with .idx and .dict or .dict.dz), XDXF (.xdxf), MDict (.mdx, including files that only encrypt their index). Babylon .bgl and SQLite are not supported.";
                y = self.hint(p, w, y, hint);
                let _ = y;
                let foot = format!("Data folder: {}", self.dir.to_string_lossy());
                let f = self.fit(p, &foot, 9.0, w - PAD * 2);
                p.text_at(&f, PAD, h - 24, 9.0, 400, false, t.dim, false);
            }
            View::Settings => {
                y = self.page_title(p, y, "Settings", "saved to hoverdict.json in the data folder");
                let rows = self.settings_rows();
                let label_w = (w - PAD * 2 - 260).max(160);
                y -= 4;
                for (i, (label, value, opts)) in rows.iter().enumerate() {
                    let lab = self.fit(p, label, 10.0, label_w);
                    p.text_at(&lab, PAD, y + 7, 10.0, 400, false, t.text, false);
                    let vtxt = if opts.len() > 1 {
                        format!("{} \u{25be}", value)
                    } else {
                        value.clone()
                    };
                    let (vw, vh) = p.measure_text(&vtxt, 10.0, 400, false);
                    let vr = RECT { left: w - PAD - vw.max(96) - 20, top: y + 2, right: w - PAD, bottom: y + 22 };
                    p.fill(vr, t.card);
                    p.text_at(&vtxt, vr.left + 10, y + (24 - vh) / 2 - 2, 10.0, 400, false, t.text, false);
                    p.hline(PAD, w - PAD, y + 23, t.sep);
                    self.page_row.push((i, RECT { left: 0, top: y, right: w, bottom: y + 23 }));
                    y += 23;
                }
                let foot = format!(
                    "Data folder: {}    Wiktionary CC BY-SA 4.0, WordNet 3.0, Tatoeba CC BY 2.0 FR, Arabic WordNet CC BY-SA 3.0, CMUdict BSD",
                    self.dir.to_string_lossy()
                );
                let f = self.fit(p, &foot, 9.0, w - PAD * 2);
                p.text_at(&f, PAD, h - 24, 9.0, 400, false, t.dim, false);
            }
            View::Favourites => {
                let total = self.favs.len();
                y = self.page_title(p, y, "Favourites", &format!("{} words", total));
                let list = self.favs.clone();
                self.fav_rows.clear();
                let meaning_w = (w - PAD * 2 - 540).max(140);
                let cols = [("Word", 220), ("Meaning", meaning_w), ("Saved", 110), ("State", 110)];
                let mut rows: Vec<Vec<String>> = Vec::new();
                for (i, f) in list.iter().enumerate() {
                    let state = store::saved_state(&f.word);
                    let ok = match self.fav_filter {
                        1 => state == "tolearn",
                        2 => !state.is_empty() && state != "tolearn",
                        _ => true,
                    };
                    if !ok {
                        continue;
                    }
                    let state_name = match state.as_str() {
                        "tolearn" => "to learn",
                        "known" => "known",
                        "special" => "special",
                        "" => "saved",
                        other => other,
                    };
                    rows.push(vec![
                        self.fit(p, &f.word, 10.0, 200),
                        self.fit(p, &f.meaning, 10.0, meaning_w - 16),
                        self.fit(p, &f.saved, 10.0, 96),
                        self.fit(p, state_name, 10.0, 96),
                    ]);
                    self.fav_rows.push(i);
                }
                let sel_row = self.fav_sel.and_then(|s| self.fav_rows.iter().position(|x| *x == s));
                y = self.table(p, w, y, &cols, &rows, sel_row);
                y += 6;
                let fname = ["All words", "To learn", "Known"][self.fav_filter as usize % 3];
                let has_sel = self.fav_sel.is_some();
                y = self.buttons(
                    p,
                    y,
                    &[
                        (CMD_FAV_OPEN, "Open", has_sel),
                        (CMD_FAV_LOOKUP, "Look up the selected word", has_sel),
                        (CMD_FAV_DELETE, "Delete", has_sel),
                        (CMD_FAV_EXPORT, "Export...", false),
                        (CMD_FAV_FILTER, fname, true),
                    ],
                );
                let _ = y;
                let foot = format!("Show {} words   saved.tsv in {}", rows.len(), self.dir.to_string_lossy());
                let f = self.fit(p, &foot, 9.0, w - PAD * 2);
                p.text_at(&f, PAD, h - 24, 9.0, 400, false, t.dim, false);
            }
            View::Quiz => {
                y = self.page_title(p, y, "Quiz: pick the right meaning", "");
                let q = self.quiz.clone();
                if q.opts.is_empty() {
                    y = self.hint(p, w, y + 8, "Add a few words to the favourites first: the quiz is built from them.");
                } else {
                    p.text_at(&q.q, PAD, y + 8, 20.0, 700, false, t.text, false);
                    y += 48;
                    for (i, opt) in q.opts.iter().enumerate() {
                        let r = RECT { left: PAD, top: y, right: w - PAD, bottom: y + 30 };
                        let good = q.picked.is_some() && i == q.answer;
                        let chosen = q.picked == Some(i);
                        if good || chosen {
                            p.fill(r, t.card);
                        }
                        p.hline(PAD, w - PAD, y + 29, t.sep);
                        let fg = if good { t.accent } else if chosen { t.dim } else { t.text };
                        p.text_at(opt, PAD + 12, y + 8, 10.5, 400, false, fg, crate::model::mostly_arabic(opt));
                        if q.picked.is_some() {
                            let mark = if good { "\u{2713} right" } else if chosen { "\u{2717} wrong" } else { "" };
                            if !mark.is_empty() {
                                let (mw, mh) = p.measure_text(mark, 10.0, 700, false);
                                let mg = if good { t.accent } else { t.dim };
                                p.text_at(mark, w - PAD - mw - 6, y + (30 - mh) / 2, 10.0, 700, false, mg, false);
                            }
                        }
                        if q.picked.is_none() {
                            self.page_btn.push((CMD_QUIZ_ANSWER + i as u16, r));
                        }
                        y += 32;
                    }
                    y += 4;
                    let line = format!("Score: {} of {}", q.score, q.asked);
                    p.text_at(&line, PAD, y, 10.5, 700, false, t.dim, false);
                    y += 24;
                    y = self.buttons(
                        p,
                        y,
                        &[(CMD_QUIZ_NEXT, "Next question", true), (CMD_SPEAK, "Pronounce the question word", false)],
                    );
                    if q.picked.is_some() {
                        let m = format!("Meaning: {}", q.meaning);
                        y = self.hint(p, w, y, &m);
                    }
                    let _ = y;
                }
            }
            _ => {}
        }
    }
}

fn page_row_click(a: &mut App, _hwnd: HWND, i: usize, _w: i32) {
    match a.view {
        View::Dictionaries => {
            a.dict_sel = if a.dict_sel == Some(i) { None } else { Some(i) };
        }
        View::Settings => a.apply_setting(i),
        View::Favourites => {
            let fi = a.fav_rows.get(i).copied().unwrap_or(i);
            a.fav_sel = if a.fav_sel == Some(fi) { None } else { Some(fi) };
        }
        _ => {}
    }
}

fn page_button(a: &mut App, hwnd: HWND, id: u16, w: i32) {
    if id >= CMD_QUIZ_ANSWER && id < CMD_QUIZ_ANSWER + 4 {
        let pick = (id - CMD_QUIZ_ANSWER) as usize;
        if a.quiz.picked.is_none() && pick < a.quiz.opts.len() {
            a.quiz.picked = Some(pick);
            a.quiz.asked += 1;
            if pick == a.quiz.answer {
                a.quiz.score += 1;
            }
        }
        return;
    }
    match id {
        CMD_QUIZ_NEXT => a.new_question(),
        CMD_FAV_OPEN | CMD_FAV_LOOKUP => {
            if let Some(i) = a.fav_sel {
                if let Some(f) = a.favs.get(i).cloned() {
                    a.query = f.word.clone();
                    a.view = View::Search;
                    unsafe {
                        let q = crate::ui::wide(&a.query);
                        SetWindowTextW(a.edit, PCWSTR(q.as_ptr()));
                        SetFocus(a.edit);
                    }
                    a.run_search(w);
                }
            }
        }
        CMD_FAV_DELETE => {
            if let Some(i) = a.fav_sel {
                if i < a.favs.len() {
                    let gone = a.favs.remove(i);
                    store::save_favs(&a.dir, &a.favs);
                    a.fav_sel = None;
                    a.status = format!("deleted {}", gone.word);
                }
            }
        }
        CMD_FAV_FILTER => {
            a.fav_filter = (a.fav_filter + 1) % 3;
        }
        _ => do_command(a, hwnd, id, w),
    }
}

fn do_command(a: &mut App, hwnd: HWND, id: u16, w: i32) {
    match id {
        CMD_NEW_TAB => a.new_tab(w),
        CMD_CLOSE_TAB => a.close_tab(w),
        CMD_EXIT => {
            unsafe {
                DestroyWindow(hwnd);
            }
        }
        CMD_CLEAR_BOX => {
            a.query.clear();
            unsafe {
                SetWindowTextW(a.edit, w!(""));
            }
            a.welcome_page(w);
        }
        CMD_CLEAR_HISTORY => {
            let hp = store::history_path(&a.dir);
            let _ = std::fs::write(&hp, "");
            a.open_history(w);
        }
        CMD_PAGE_SEARCH => {
            a.view = View::Search;
            if a.query.is_empty() {
                a.welcome_page(w);
            } else {
                a.run_search(w);
            }
        }
        CMD_PAGE_HISTORY => a.open_history(w),
        CMD_ADD_FOLDER => {
            if let Some(folder) = pick_folder(hwnd) {
                add_extra(&folder);
                a.reindex();
            }
        }
        CMD_ADD_FILES => {
            let picks = pick_files(hwnd);
            if !picks.is_empty() {
                for f in picks.iter() {
                    add_extra(f);
                }
                a.reindex();
            }
        }
        CMD_RELOAD_DICTS => {
            let _ = std::fs::remove_file(a.index_path());
            a.reindex();
        }
        CMD_OPEN_DICT_DIR => {
            let mut opened = false;
            if let Some(appdata) = appdata_dir() {
                let d = appdata.join("HoverDict").join("dicts");
                let _ = std::fs::create_dir_all(&d);
                opened = open_folder(&d);
            }
            if !opened {
                a.status = "the dictionaries folder could not be opened".into();
            }
        }
        CMD_COPY_WORD => {
            if let Some(e) = a.entry.clone() {
                let _ = e;
                a.status = "copying to the clipboard is not built yet".into();
            }
        }
        CMD_COPY_DEF => {
            if let Some(e) = a.entry.clone() {
                let mut out = String::new();
                for (i, s) in e.senses.iter().enumerate() {
                    out.push_str(&format!("{}. {}\n", i + 1, s.text));
                }
                let _ = out;
                a.status = "copying to the clipboard is not built yet".into();
            }
        }
        CMD_ABOUT => {
            let n = a.idx.as_ref().map(|i| i.n).unwrap_or(0);
            let body = format!(
                "HoverDict for Windows, Rust build {}\n\n{} entries indexed\n{} dictionary files\n\nWiktionary (Arabic and English) via kaikki.org, CC BY-SA 4.0; WordNet 3.0, Princeton licence; Tatoeba EN-AR, CC BY 2.0 FR; Arabic WordNet, CC BY-SA 3.0; CMUdict, BSD.",
                crate::VERSION,
                n,
                a.all_files().len()
            );
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "About HoverDict".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
            }
        }
        CMD_DIAG => {
            let body = format!(
                "index entries: {}\ndictionary files: {}\nindex open: {:.2} ms\nsearch + layout: {:.2} ms\npaint: {:.2} ms\nlaunch to ready: {:.0} ms",
                a.idx.as_ref().map(|i| i.n).unwrap_or(0),
                a.all_files().len(),
                a.t_open,
                a.t_search,
                a.t_paint,
                a.t_ready
            );
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "Diagnostics".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
            }
        }
        CMD_PAGE_FAV => {
            a.view = View::Favourites;
        }
        CMD_PAGE_QUIZ => {
            if a.quiz.opts.is_empty() {
                a.new_question();
            }
            a.view = View::Quiz;
        }
        CMD_PAGE_DICTS => {
            a.dict_table();
            a.view = View::Dictionaries;
        }
        CMD_PAGE_SETTINGS => {
            a.view = View::Settings;
        }
        CMD_SAVE_WORD => {
            a.save_current();
        }
        CMD_BIGGER => a.set_zoom(a.settings.zoom + 0.15, hwnd),
        CMD_SMALLER => a.set_zoom(a.settings.zoom - 0.15, hwnd),
        CMD_PIN_FOLDER => {
            if let Some(folder) = pick_folder(hwnd) {
                let path = folder.to_string_lossy().to_string();
                if !a.pins.iter().any(|x| x == &path) {
                    a.pins.push(path);
                }
                a.save_now();
            }
        }
        CMD_PIN_RECENT => {
            a.status = if a.pins.is_empty() {
                "Nothing yet".to_string()
            } else {
                format!("{} pinned folders on the bar", a.pins.len())
            };
        }
        CMD_REMOVE_DICT => {
            let sel = a.dict_sel.and_then(|i| a.dict_paths().get(i).cloned());
            match sel {
                Some(path) => {
                    let folder = path.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                    if remove_extra(&folder) {
                        a.dict_rows.clear();
                        a.dict_table();
                        a.status = format!("removed {}", folder);
                        a.reindex();
                    } else {
                        a.status = format!("{} is in a built-in folder: delete the file to remove it", path.to_string_lossy());
                    }
                }
                None => {
                    a.status = "pick a dictionary row first".to_string();
                }
            }
        }
        _ => {
            a.status = "that part of the program is not built yet".into();
        }
    }
}

// The menu bar. Items whose feature is not in the Rust build yet are greyed, so nothing
// on screen promises something that does not happen.
fn build_menu(hwnd: HWND) {
    unsafe {
        let file = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(file, MF_STRING, CMD_NEW_TAB as usize, w!("New tab\tCtrl+T"));
        let _ = AppendMenuW(file, MF_STRING, CMD_CLOSE_TAB as usize, w!("Close tab\tCtrl+W"));
        let _ = AppendMenuW(file, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(file, MF_STRING | MF_GRAYED, CMD_EXPORT_SAVED as usize, w!("Export saved words to CSV..."));
        let _ = AppendMenuW(file, MF_STRING | MF_GRAYED, CMD_IMPORT_LIST as usize, w!("Import a word list..."));
        let _ = AppendMenuW(file, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(file, MF_STRING, CMD_EXIT as usize, w!("Exit"));

        let edit = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(edit, MF_STRING | MF_GRAYED, CMD_COPY_WORD as usize, w!("Copy the word"));
        let _ = AppendMenuW(edit, MF_STRING | MF_GRAYED, CMD_COPY_DEF as usize, w!("Copy the definition"));
        let _ = AppendMenuW(edit, MF_STRING, CMD_CLEAR_BOX as usize, w!("Clear the search box"));
        let _ = AppendMenuW(edit, MF_STRING, CMD_CLEAR_HISTORY as usize, w!("Clear the lookup history"));

        let view = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(view, MF_STRING, CMD_VIEW_FULL as usize, w!("Full mode"));
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_VIEW_COMPACT as usize, w!("Compact mode\tCtrl+M"));
        let _ = AppendMenuW(view, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_THEME_DARK as usize, w!("Theme: Dark"));
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_THEME_LIGHT as usize, w!("Theme: Light"));
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_THEME_VERBACE as usize, w!("Theme: Verbace-like"));
        let _ = AppendMenuW(view, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(view, MF_STRING, CMD_BIGGER as usize, w!("Bigger text"));
        let _ = AppendMenuW(view, MF_STRING, CMD_SMALLER as usize, w!("Smaller text"));

        let tools = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(tools, MF_STRING, CMD_DIAG as usize, w!("Diagnostics..."));
        let _ = AppendMenuW(tools, MF_STRING | MF_GRAYED, CMD_PAUSE_HOVER as usize, w!("Pause hover for 30 minutes"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_OPEN_DICT_DIR as usize, w!("Open the dictionaries folder"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_RELOAD_DICTS as usize, w!("Reload dictionaries"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_ADD_FOLDER as usize, w!("Add a dictionary folder..."));
        let _ = AppendMenuW(tools, MF_STRING, CMD_ADD_FILES as usize, w!("Add dictionary files..."));
        let _ = AppendMenuW(tools, MF_STRING | MF_GRAYED, CMD_PACKS as usize, w!("Dictionary packs..."));

        let help = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(help, MF_STRING, CMD_ABOUT as usize, w!("About HoverDict"));
        let _ = AppendMenuW(help, MF_STRING | MF_GRAYED, CMD_SHORTCUTS as usize, w!("Keyboard shortcuts"));

        let bar = CreateMenu().unwrap_or_default();
        let _ = AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("File"));
        let _ = AppendMenuW(bar, MF_POPUP, edit.0 as usize, w!("Edit"));
        let _ = AppendMenuW(bar, MF_POPUP, view.0 as usize, w!("View"));
        let _ = AppendMenuW(bar, MF_POPUP, tools.0 as usize, w!("Tools"));
        let _ = AppendMenuW(bar, MF_POPUP, help.0 as usize, w!("Help"));
        SetMenu(hwnd, bar);
    }
}

// ---- where dictionaries live, and how he points at them ----
#[cfg(windows)]
pub mod dictpaths {
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS,
    BROWSEINFOW,
};

pub fn appdata_dir() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(PathBuf::from)
}

pub fn profile_dir() -> Option<PathBuf> {
    std::env::var("USERPROFILE").ok().map(PathBuf::from)
}

pub fn is_dict_ext(p: &std::path::Path) -> bool {
    matches!(
        p.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref(),
        Some("mdx") | Some("ifo") | Some("dsl") | Some("dz") | Some("xdxf") | Some("tsv")
    )
}

// The folders he added himself, kept in our own file so the .NET app's settings.json
// is never rewritten behind its back.
pub fn extra_list_path() -> Option<PathBuf> {
    appdata_dir().map(|a| a.join("HoverDict").join("rust-dicts.txt"))
}

pub fn read_extra() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = extra_list_path() {
        if let Ok(t) = std::fs::read_to_string(&p) {
            for line in t.lines() {
                let s = line.trim().trim_start_matches('\u{feff}');
                if !s.is_empty() {
                    v.push(PathBuf::from(s));
                }
            }
        }
    }
    v
}

pub fn add_extra(p: &std::path::Path) {
    if let Some(f) = extra_list_path() {
        if let Some(parent) = f.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut t = std::fs::read_to_string(&f).unwrap_or_default();
        let s = p.to_string_lossy().to_string();
        if !t.lines().any(|l| l.trim().eq_ignore_ascii_case(&s)) {
            if !t.is_empty() && !t.ends_with('\n') {
                t.push('\n');
            }
            t.push_str(&s);
            t.push('\n');
            let _ = std::fs::write(&f, t);
        }
    }
}

// Reads a JSON array of strings under a key, escapes and all, so a Windows path written
// as "C:\\Dicts" comes back as C:\Dicts instead of being dropped.
pub fn json_strings_after(text: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let text = text.trim_start_matches('\u{feff}');
    let k = format!("\"{}\"", key);
    let i = match text.find(&k) {
        Some(i) => i + k.len(),
        None => return out,
    };
    let rest = &text[i..];
    let bytes = rest.as_bytes();
    let a = match rest.find('[') {
        Some(a) => a,
        None => return out,
    };
    let mut j = a + 1;
    while j < bytes.len() {
        match bytes[j] as char {
            ']' => break,
            '"' => {
                let mut s = String::new();
                j += 1;
                while j < bytes.len() {
                    let ch = bytes[j] as char;
                    if ch == '\\' {
                        j += 1;
                        if j >= bytes.len() {
                            break;
                        }
                        match bytes[j] as char {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            'u' => {
                                let end = (j + 5).min(bytes.len());
                                let hex = String::from_utf8_lossy(&bytes[j + 1..end]).to_string();
                                if let Ok(code) = u32::from_str_radix(hex.trim(), 16) {
                                    if let Some(c) = char::from_u32(code) {
                                        s.push(c);
                                    }
                                }
                                j += 4;
                            }
                            other => s.push(other),
                        }
                    } else if ch == '"' {
                        break;
                    } else {
                        s.push(ch);
                    }
                    j += 1;
                }
                out.push(s);
            }
            _ => {}
        }
        j += 1;
    }
    out
}

// Walk the user profile for dictionary files, skipping the folders that would make this
// take minutes. Used only when nothing was found where the app expects dictionaries.
pub fn scan_profile() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(root) = profile_dir() {
        scan_walk(&root, 0, &mut out, 64);
    }
    out
}

fn scan_walk(d: &std::path::Path, depth: u32, out: &mut Vec<PathBuf>, budget: usize) {
    if depth > 4 || out.len() >= budget {
        return;
    }
    let name = d.file_name().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    if matches!(name.as_str(), "appdata" | "node_modules" | ".git" | "windows" | "temp" | "cache") {
        return;
    }
    let rd = match std::fs::read_dir(d) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            scan_walk(&p, depth + 1, out, budget);
        } else if is_dict_ext(&p) {
            out.push(p);
        }
        if out.len() >= budget {
            return;
        }
    }
}

pub fn pick_files(owner: HWND) -> Vec<PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 65536];
        let filter: Vec<u16> = "Dictionary files\0*.mdx;*.ifo;*.dsl;*.dz;*.tsv\0All files\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title: Vec<u16> = "Add dictionary files".encode_utf16().chain(std::iter::once(0)).collect();
        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = PCWSTR(filter.as_ptr());
        ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = PCWSTR(title.as_ptr());
        ofn.Flags = OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        if !GetOpenFileNameW(&mut ofn).as_bool() {
            return Vec::new();
        }
        let mut parts: Vec<String> = Vec::new();
        let mut i = 0;
        while i < buf.len() {
            let start = i;
            while i < buf.len() && buf[i] != 0 {
                i += 1;
            }
            if i == start {
                break;
            }
            parts.push(String::from_utf16_lossy(&buf[start..i]));
            i += 1;
        }
        let mut out = Vec::new();
        if parts.len() == 1 {
            out.push(PathBuf::from(&parts[0]));
        } else if parts.len() > 1 {
            let dir = PathBuf::from(&parts[0]);
            for n in parts.iter().skip(1) {
                out.push(dir.join(n));
            }
        }
        out
    }
}

pub fn open_folder(p: &std::path::Path) -> bool {
    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let path: Vec<u16> = p.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let r = windows::Win32::UI::Shell::ShellExecuteW(
            HWND(std::ptr::null_mut()),
            PCWSTR(op.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        r.0 as usize > 32
    }
}

pub fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let mut name = vec![0u16; 1024];
        let title: Vec<u16> = "Add a dictionary folder".encode_utf16().chain(std::iter::once(0)).collect();
        let mut bi = BROWSEINFOW::default();
        bi.hwndOwner = owner;
        bi.pszDisplayName = PWSTR(name.as_mut_ptr());
        bi.lpszTitle = PCWSTR(title.as_ptr());
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut path = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut path).as_bool();
        CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
        if !ok {
            return None;
        }
        let s: String = String::from_utf16_lossy(&path).trim_end_matches('\u{0}').to_string();
        if s.is_empty() {
            None
        } else {
            Some(PathBuf::from(s))
        }
    }
}
}


// ---- the self test: the exe runs itself the way a person would, and photographs itself ----

fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// The window's own pixels, off its own device context.
fn shot_window(hwnd: HWND, path: &std::path::Path) -> bool {
    unsafe {
        let mut rc = RECT::default();
        if GetClientRect(hwnd, &mut rc).is_err() {
            return false;
        }
        let (w, h) = (rc.right, rc.bottom);
        if w <= 0 || h <= 0 {
            return false;
        }
        let sf = match Surface::new(w, h) {
            Some(x) => x,
            None => return false,
        };
        let src = GetDC(hwnd);
        let ok = BitBlt(sf.dc, 0, 0, w, h, src, 0, 0, SRCCOPY).is_ok();
        ReleaseDC(hwnd, src);
        ok && sf.save(&path.to_string_lossy()).is_ok()
    }
}

fn post_hover(hwnd: HWND, word: &str) {
    let b = word.as_bytes().to_vec().into_boxed_slice();
    let n = b.len();
    let ptr = Box::into_raw(b) as *mut u8;
    unsafe {
        let _ = PostMessageW(hwnd, WM_HOVER, WPARAM(n), LPARAM(ptr as isize));
    }
    pump();
}

// A drop the way Explorer makes one: the same message, the same list of paths.
fn synth_drop(hwnd: HWND, paths: &[String]) -> bool {
    unsafe {
        let mut names: Vec<u16> = Vec::new();
        for p in paths {
            for u in p.encode_utf16() {
                names.push(u);
            }
            names.push(0);
        }
        names.push(0);
        let size = 20 + names.len() * 2;
        let h = match windows::Win32::System::Memory::GlobalAlloc(
            windows::Win32::System::Memory::GMEM_MOVEABLE | windows::Win32::System::Memory::GMEM_ZEROINIT,
            size,
        ) {
            Ok(h) => h,
            Err(_) => return false,
        };
        if h.0.is_null() {
            return false;
        }
        let base = windows::Win32::System::Memory::GlobalLock(h) as *mut u8;
        if base.is_null() {
            return false;
        }
        std::ptr::write_unaligned(base as *mut u32, 20);
        std::ptr::write_unaligned(base.add(16) as *mut i32, 1);
        let dst = base.add(20) as *mut u16;
        std::ptr::copy_nonoverlapping(names.as_ptr(), dst, names.len());
        let _ = windows::Win32::System::Memory::GlobalUnlock(h);
        let _ = PostMessageW(hwnd, WM_DROPFILES, WPARAM(h.0 as usize), LPARAM(0));
    }
    true
}

fn selftest(hwnd: HWND, out: &std::path::Path) -> i32 {
    let a = unsafe { app() };
    let mut lines: Vec<String> = Vec::new();
    let mut fails = 0;
    let _ = std::fs::create_dir_all(out);
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
    }
    let (w, h) = (rc.right, rc.bottom);
    // The exe has no console, so a panic has to be written down somewhere.
    let pan = out.join("selftest-panic.txt");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&pan, format!("{}\n", info));
    }));

    // 1: it launched
    let entries = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    lines.push(format!(
        "1 launch: window {}x{}, index {} entries, ready {:.0} ms",
        w, h, entries, a.t_ready
    ));
    if entries == 0 {
        fails += 1;
        lines.push("   FAIL the index is empty".into());
    }

    // 2: a search, the way typing does it
    a.query = "car".to_string();
    unsafe {
        SetWindowTextW(a.edit, w!("car"));
    }
    a.run_search(w);
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    lines.push(format!(
        "2 search car: {} matches, page {} blocks, height {}",
        a.hits.len(),
        a.page.len(),
        a.page_h
    ));
    if a.entry.is_none() {
        fails += 1;
        lines.push("   FAIL no entry for the word".into());
    }
    let shot = out.join("selftest-search.png");
    lines.push(format!("   picture {} {}", shot.display(), shot_window(hwnd, &shot)));

    // 3: every page
    let mut page_report: Vec<String> = Vec::new();
    a.dict_table();
    page_report.push(format!("Dictionaries {} rows", a.dict_rows.len()));
    a.view = View::Dictionaries;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    let shot = out.join("selftest-dictionaries.png");
    let _ = shot_window(hwnd, &shot);
    a.view = View::Settings;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    page_report.push(format!("Settings {} rows", a.settings_rows().len()));
    let shot = out.join("selftest-settings.png");
    let _ = shot_window(hwnd, &shot);
    a.view = View::Favourites;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    page_report.push(format!("Favourites {} rows", a.favs.len()));
    let shot = out.join("selftest-favourites.png");
    let _ = shot_window(hwnd, &shot);
    a.new_question();
    a.view = View::Quiz;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    page_report.push(format!("Quiz {} choices", a.quiz.opts.len()));
    let shot = out.join("selftest-quiz.png");
    let _ = shot_window(hwnd, &shot);
    lines.push(format!("3 pages: {}", page_report.join(", ")));
    a.view = View::Search;
    a.run_search(w);
    pump();

    // 4: tabs
    let before = a.tabs.len();
    a.new_tab(w);
    a.query = "book".to_string();
    a.run_search(w);
    pump();
    lines.push(format!(
        "4 tabs: {} then {}, titles {:?}",
        before,
        a.tabs.len(),
        a.tabs.iter().map(|t| t.title.clone()).collect::<Vec<String>>()
    ));
    if a.tabs.len() != before + 1 {
        fails += 1;
        lines.push("   FAIL the tab did not open".into());
    }
    a.close_tab(w);
    pump();

    // 5: zoom, and the value it leaves behind
    a.query = "car".to_string();
    a.run_search(w);
    pump();
    let h100 = a.page_h;
    a.set_zoom(1.15, hwnd);
    pump();
    let h115 = a.page_h;
    a.set_zoom(0.85, hwnd);
    pump();
    let h85 = a.page_h;
    a.set_zoom(1.0, hwnd);
    pump();
    lines.push(format!(
        "5 zoom: page height {} at 1.00, {} at 1.15, {} at 0.85, saved zoom {}",
        h100, h115, h85, a.settings.zoom
    ));
    if !(h115 > h100 && h85 < h100) {
        fails += 1;
        lines.push("   FAIL the zoom did not change the page".into());
    }

    // 6: a dictionary dropped on the window, read where it sits
    let fixture = out.join("selftest-drop.tsv");
    let _ = std::fs::write(&fixture, "hoverprobe\tn.\ta word dropped on the window\n");
    let before = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    let files_before = a.all_files().len();
    let mut found = false;
    let drop_ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    if synth_drop(hwnd, &[fixture.to_string_lossy().to_string()]) {
        pump();
        for _ in 0..80 {
            pump();
            found = a.idx.as_ref().and_then(|i| i.exact("hoverprobe")).is_some();
            if found {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    }));
    let after = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    let built = BUILD.lock().ok().and_then(|g| g.map(|(e, f, ms)| (e, f, ms)));
    let registered = extra_list_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| t.contains("selftest-drop.tsv"))
        .unwrap_or(false);
    let solo = build_index(&[fixture.clone()], &out.join("probe.hdi"));
    lines.push(format!(
        "   fixture read alone: files {} entries {} errors {:?}",
        solo.files, solo.entries, solo.errors
    ));
    let tail: Vec<String> = a.log.iter().rev().take(3).cloned().collect();
    lines.push(format!("   notes {:?}", tail));
    lines.push(format!("   building still {}", a.building));
    lines.push(format!(
        "6 drop: files seen {} -> {}, entries {} -> {}, word found {}, registered in place {}, status: {}",
        files_before, a.all_files().len(), before, after, found, registered, a.status
    ));
    lines.push(format!("   rebuild reported {:?}", built));
    if !registered || !found {
        fails += 1;
        lines.push("   FAIL the dropped file was not taken".into());
    }

    // 7: a hover over real text in a real window, read off the screen
    a.settings.hover = true;
    a.settings.ocr = true;
    a.hover_on = true;
    a.hover_busy = false;
    a.last_hover.clear();
    a.settings.dwell_ms = 150;
    a.probe = Some((120, 540, "car".to_string()));
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    let mut wr = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut wr);
        SetCursorPos(wr.left + 160, wr.top + 34 + 560);
    }
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, w, h, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = UpdateWindow(hwnd);
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    let mut shown = false;
    let hover_ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    for _ in 0..80 {
        // Keep the dwell anchored on the pointer, so the "moved away" rule never fires
        // while the test waits for the word.
        let (cx, cy) = crate::hover::cursor();
        a.dwell_pt = (cx, cy);
        if a.dwell_start == 0 {
            a.dwell_start = crate::hover::now_ms() - 500;
        }
        a.hover_busy = false;
        hover_tick();
        pump();
        if a.show_popup {
            shown = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    }));
    lines.push(format!("   drop step completed {}, hover step completed {}", drop_ok.is_ok(), hover_ok.is_ok()));
    let last = crate::ocr::LAST.lock().ok().and_then(|g| {
        g.as_ref().map(|r| format!("{:?} grab {:.1} prep {:.1} read {:.1}", r.text, r.ms_grab, r.ms_prep, r.ms_ocr))
    });
    let ocrlog: Vec<String> = crate::hover::OCRLOG.lock().map(|g| g.clone()).unwrap_or_default();
    lines.push(format!(
        "7 hover: popup {} at {}, word {:?}, reader {:?}",
        shown, a.show_popup, a.popup_word, last
    ));
    for l in ocrlog.iter().take(6) {
        lines.push(format!("   stage: {}", l));
    }
    if shown {
        let shot = out.join("selftest-hover.png");
        let ok = if a.popup.is_invalid() { false } else { shot_window(a.popup, &shot) };
        lines.push(format!("   picture {} {}", shot.display(), ok));
    } else {
        fails += 1;
        lines.push("   FAIL no popup appeared".into());
    }

    // 8: the three panel modes, each photographed
    let word = if a.popup_word.is_empty() { "car".to_string() } else { a.popup_word.clone() };
    for mode in 0..3u8 {
        a.settings.panel = mode;
        unsafe {
            ShowWindow(a.popup, SW_HIDE);
        }
        a.show_popup = false;
        a.last_hover.clear();
        a.build_popup(&word);
        if a.popup.is_invalid() {
            a.popup = unsafe { make_popup(a.hwnd) };
        }
        let pw = a.popup_w;
        let ph = a.popup_h;
        let mut wr = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd, &mut wr);
            SetWindowPos(a.popup, HWND_TOPMOST, wr.left + 470, wr.top + 300, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(a.popup, None, true);
            let _ = UpdateWindow(a.popup);
        }
        a.popup_rect = RECT { left: wr.left + 470, top: wr.top + 300, right: wr.left + 470 + pw, bottom: wr.top + 300 + ph };
        a.show_popup = true;
        std::thread::sleep(std::time::Duration::from_millis(250));
        lines.push(format!("   panel {}: flag {} popup visible {}", mode, a.show_popup, unsafe { IsWindowVisible(a.popup).as_bool() }));
        pump();
        let shot = out.join(format!("selftest-panel{}.png", mode));
        let ok = if a.popup.is_invalid() { false } else { shot_window(a.popup, &shot) };
        lines.push(format!(
            "8 panel {}: popup {}x{}, shown {}, picture {} {}",
            mode, a.popup_w, a.popup_h, a.show_popup, shot.display(), ok
        ));
        if !ok {
            fails += 1;
        }
    }
    a.probe = None;
    a.settings.panel = 0;

    lines.push(format!("selftest exit {}", if fails == 0 { 0 } else { 1 }));
    let report = out.join("selftest.txt");
    let _ = std::fs::write(&report, lines.join("\n") + "\n");
    for l in lines.iter() {
        println!("{}", l);
    }
    if fails == 0 {
        0
    } else {
        1
    }
}

pub fn run(args: Vec<String>) {
    crate::ocr::start();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let phase = arg(&args, "--phase").unwrap_or_else(|| "all".into());
    let shot = arg(&args, "--screenshot");
    let dump = arg(&args, "--ui-dump");

    let mut a = Box::new(App::new(dir));
    // A dictionary file given straight to the check: build its index in place.
    if let Ok(f) = std::env::var("HOVERDICT_MDX") {
        let files = vec![PathBuf::from(f)];
        let out = a.index_path();
        let t0 = std::time::Instant::now();
        let r = build_index(&files, &out);
        a.t_build = t0.elapsed().as_secs_f64() * 1000.0;
        a.note(&format!("check index: entries {} in {:.0} ms", r.entries, a.t_build));
        for e in r.errors.iter() {
            a.note(&format!("dict error: {}", e));
        }
    }
    if phase == "startup" && std::env::var("HOVERDICT_COLD").is_ok() {
        let _ = std::fs::remove_file(a.index_path());
    }
    // The index is the whole speed story: open it straight from disk. On a true
    // first run there is nothing to open yet, so the window comes up first and the
    // build runs on a worker thread instead of holding the launch.
    if !a.open_index() {
        if shot.is_some() {
            a.rebuild_index();
        } else {
            a.building = true;
            a.status = "first run: building the index from the dictionary files, once".into();
        }
    }
    a.t_ready = since_launch_ms();
    unsafe {
        APP = &mut *a;
    }

    if let Some(shot_path) = shot {
        run_phase(&phase, &shot_path, dump.as_deref());
        return;
    }

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(DARK.bg),
            lpszClassName: w!("HoverDictRust"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let pc = WNDCLASSW {
            lpfnWndProc: Some(popup_proc),
            hInstance: hinst.into(),
            lpszClassName: w!("HoverDictPopup"),
            ..Default::default()
        };
        RegisterClassW(&pc);
        let app = app();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("HoverDictRust"),
            w!("HoverDict"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            app.settings.width,
            app.settings.height,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.is_invalid() {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        // Files and folders can be dropped on the window: they are read where they sit.
        windows::Win32::UI::Shell::DragAcceptFiles(hwnd, true);
        // The self test drives this same window and photographs it.
        if let Some(dir) = arg(&args, "--selftest") {
            let code = selftest(hwnd, std::path::Path::new(&dir));
            std::process::exit(code);
        }
        app.t_ready = since_launch_ms();
        if app.building {
            let files = app.all_files();
            let out = app.index_path();
            let h = hwnd.0 as usize;
            std::thread::spawn(move || {
                let t0 = std::time::Instant::now();
                let r = build_index(&files, &out);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if let Ok(mut g) = BUILD.lock() {
                    *g = Some((r.entries, r.files, ms));
                }
                unsafe {
                    let _ = PostMessageW(HWND(h as *mut _), WM_INDEXED, WPARAM(0), LPARAM(0));
                }
            });
        }
        // Warm the text path (font loading, Arabic shaping) off the message loop, so
        // the first keystroke after launch costs the same as every one after it.
        std::thread::spawn(|| unsafe {
            if let Some(s) = Surface::new(360, 140) {
                let mut p = Painter::new(s.dc);
                let t = &DARK;
                let en = Run {
                    s: "a road vehicle with four wheels".into(),
                    pt: 11.5,
                    weight: 400,
                    italic: false,
                    color: t.text,
                };
                let ar = Run {
                    s: "\u{0633}\u{064A}\u{0627}\u{0631}\u{0629}: \u{0645}\u{0631}\u{0643}\u{0628}\u{0629}".into(),
                    pt: 14.0,
                    weight: 400,
                    italic: false,
                    color: t.trans,
                };
                p.para(&en, 0, 0, 320, false);
                p.para(&ar, 0, 24, 320, true);
                p.row(&[en.clone()], 0, 48, 10);
                // The same shapes the popup and the page measure, so the first
                // measurement in a session costs what every later one costs.
                let v: Vec<Para> = vec![
                    Para { runs: vec![en.clone()], indent: 0, gap: 2, rtl: false, kind: Kind::Para },
                    Para { runs: vec![ar.clone()], indent: 26, gap: 2, rtl: true, kind: Kind::Para },
                ];
                for it in v.iter() {
                    for r in it.runs.iter() {
                        p.measure_para(r, 380, it.rtl);
                    }
                }
            }
        });
        SetTimer(hwnd, 1, 60, None);
        crate::hover::start();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn render(app: &mut App, w: i32, h: i32, path: &str) {
    if let Some(s) = Surface::new(w, h) {
        app.offscreen = true;
        app.paint(s.dc, w, h);
        app.offscreen = false;
        if let Err(e) = s.save(path) {
            app.note(&format!("png: {}", e));
        }
    }
}

fn run_phase(phase: &str, shot: &str, dump: Option<&str>) {
    if let Some(d) = dump {
        let _ = std::fs::write(d, format!("phase {} started\n", phase));
    }
    unsafe {
        let a = app();
        let word = std::env::var("HOVERDICT_WORD").unwrap_or_else(|_| "car".to_string());
        let w = 980;
        let h = 760;
        match phase {
            "chrome" => {
                a.query.clear();
                a.run_search(w);
                a.note(&format!("chrome: welcome blocks {} height {}", a.page.len(), a.page_h));
                if let Some(d) = dump {
                    a.dump(d);
                }
                a.note("chrome: dumped before render");
                render(a, w, h, shot);
                a.note("chrome: rendered");
            }
            "menu" => {
                a.query = word.clone();
                a.run_search(w);
                a.menu_open = Some(3);
                render(a, w, h, shot);
                a.menu_open = None;
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "tabs" => {
                a.query = word.clone();
                a.run_search(w);
                a.new_tab(w);
                a.query = "harbourlight".to_string();
                a.run_search(w);
                a.new_tab(w);
                a.query = "car".to_string();
                a.run_search(w);
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "dictpage" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "dictpage"));
                }
                a.dict_table();
                a.view = View::Dictionaries;
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "settings" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "settings"));
                }
                a.view = View::Settings;
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "favs" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "favs"));
                }
                for word in ["car", "carburetor", "harbourlight", "lantern", "quay"] {
                    a.query = word.to_string();
                    a.run_search(w);
                    a.save_current();
                }
                a.view = View::Favourites;
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "quiz" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "quiz"));
                }
                for word in ["car", "carburetor", "harbourlight", "lantern", "quay"] {
                    a.query = word.to_string();
                    a.run_search(w);
                    a.save_current();
                }
                a.view = View::Quiz;
                a.new_question();
                for k in 0..4 {
                    a.note(&format!("quiz {}: answer at position {} of 4", k + 1, a.quiz.answer + 1));
                    a.new_question();
                }
                let wrong = if a.quiz.answer == 0 { 1 } else { 0 };
                a.quiz.picked = Some(wrong);
                a.quiz.asked += 1;
                if wrong == a.quiz.answer {
                    a.quiz.score += 1;
                }
                a.note(&format!("quiz picture: picked {} where the answer was {}", wrong + 1, a.quiz.answer + 1));
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "results" | "design" | "pages" | "mdx" => {
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
            "narrow" => {
                a.query = word.clone();
                a.run_search(520);
                render(a, 520, 720, shot);
            }
            "popup" => {
                a.build_popup(&word);
                let mut s = Surface::new(a.popup_w, a.popup_h).unwrap();
                a.paint_popup(s.dc, 0, 0, a.popup_w, a.popup_h);
                let _ = s.save(shot);
            }
            "hoverlive" => {
                a.query = word.clone();
                a.run_search(w);
                let t0 = std::time::Instant::now();
                a.build_popup(&word);
                a.popup_rect = RECT { left: 470, top: 300, right: 470 + a.popup_w, bottom: 300 + a.popup_h };
                a.show_popup = true;
                render(a, w, h, shot);
                a.show_popup = false;
                a.note(&format!("hoverlive: dwell end to popup filled {:.2} ms", t0.elapsed().as_secs_f64() * 1000.0));
            }
            "hoverocr" => {
                a.query = word.clone();
                a.run_search(w);
                a.probe = Some((120, 552, "HoverDict".to_string()));
                a.build_popup(&word);
                a.popup_rect = RECT { left: 470, top: 300, right: 470 + a.popup_w, bottom: 300 + a.popup_h };
                a.show_popup = true;
                if let Some(sf) = Surface::new(w, h) {
                    a.offscreen = true;
                    a.paint(sf.dc, w, h);
                    a.offscreen = false;
                    let _ = sf.save(shot);
                    // The reader runs on the very pixels this build drew, so the word it
                    // returns can be checked against the word on the page.
                    for round in 0..2 {
                        let r = crate::ocr::read_pixels(sf.pixels(), w, h, 200, 572, 0, 0, a.popup_rect, &["en-US", "ar"]);
                        a.note(&format!(
                            "hoverocr: read {} on our own pixels: prep {:.1} ms, read {:.1} ms, total {:.1} ms, word {:?}",
                            round + 1,
                            r.ms_prep,
                            r.ms_ocr,
                            r.ms_prep + r.ms_ocr,
                            r.text
                        ));
                        if round == 0 {
                            for l in r.log.iter() {
                                a.note(l);
                            }
                        }
                    }
                }
                a.show_popup = false;
                a.probe = None;
                // The live path: a job to the reader thread that holds the engines.
                crate::ocr::request(a.hwnd.0 as isize, 200, 572, a.popup_rect, &["en-US".to_string(), "ar".to_string()]);
                for _ in 0..80 {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    if let Ok(last) = crate::ocr::LAST.lock() {
                        if let Some(r) = last.as_ref() {
                            a.note(&format!(
                                "hoverocr: reader thread on the live path: grab {:.1} ms, prep {:.1} ms, read {:.1} ms, word {:?}",
                                r.ms_grab, r.ms_prep, r.ms_ocr, r.text
                            ));
                            break;
                        }
                    }
                }
                // And the grab stage off the real desktop.
                let g = crate::ocr::word_at(150, 316, RECT::default(), &["en-US", "ar"]);
                a.note(&format!(
                    "hoverocr: screen grab {:.1} ms, prep {:.1} ms, read {:.1} ms, text {:?}",
                    g.ms_grab, g.ms_prep, g.ms_ocr, g.text
                ));
                a.note(&format!("hoverocr: panel mode {} of 3 (auto, click, pin)", a.settings.panel));
            }
            "hovermode" => {
                let mode: usize = std::env::var("HOVERDICT_PANEL").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                a.settings.panel = mode as u8;
                a.query = word.clone();
                a.run_search(w);
                a.build_popup(&word);
                a.popup_rect = RECT { left: 470, top: 300, right: 470 + a.popup_w, bottom: 300 + a.popup_h };
                a.show_popup = true;
                a.status = match mode {
                    1 => "panel: click - stays until a click elsewhere".to_string(),
                    2 => "panel: pin - stays until Esc".to_string(),
                    _ => "panel: auto - hides when the mouse moves away".to_string(),
                };
                a.note(&format!(
                    "hovermode {}: popup {}x{}, {}",
                    mode, a.popup_w, a.popup_h, a.status
                ));
                render(a, w, h, shot);
                a.show_popup = false;
            }
            "startup" => {
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
            "perf" => {
                for q in ["c", "ca", "car", "carburetor"] {
                    a.query = q.to_string();
                    a.run_search(w);
                    let mut s = Surface::new(w, h).unwrap();
                    a.offscreen = true;
                    a.paint(s.dc, w, h);
                    a.offscreen = false;
                    a.note(&format!(
                        "perf: '{}' search+layout {:.2} ms, paint {:.2} ms",
                        q, a.t_search, a.t_paint
                    ));
                }
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
            "history" => {
                for q in ["car", "carburetor", "road", "engine"] {
                    a.query = q.to_string();
                    a.run_search(w);
                }
                let _ = store::set_state("car", "tolearn");
                a.open_history(w);
                render(a, w, h, shot);
            }
            _ => {
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
        }
        if let Some(d) = dump {
            a.dump(d);
        }
    }
}
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const VERSION: &str = "0.1.0";

// Every dictionary file in the folders next to the exe (and its dicts subfolder).
pub fn dict_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        collect(d, &mut out, 0);
    }
    out.sort();
    // The same file reached through two folders is one dictionary: key on the resolved path.
    let mut seen: Vec<String> = Vec::new();
    let mut uniq: Vec<PathBuf> = Vec::new();
    for p in out {
        let key = std::fs::canonicalize(&p)
            .map(|c| c.to_string_lossy().to_lowercase())
            .unwrap_or_else(|_| p.to_string_lossy().to_lowercase());
        if seen.iter().any(|k| k == &key) {
            continue;
        }
        seen.push(key);
        uniq.push(p);
    }
    uniq
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 3 {
        return;
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out, depth + 1);
            continue;
        }
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext == "mdx" {
            out.push(p);
        }
    }
}

pub struct BuildReport {
    pub entries: usize,
    pub files: usize,
    pub bytes: u64,
    pub ms: u128,
    pub errors: Vec<String>,
    pub titles: Vec<String>,
}

pub fn build_index(files: &[PathBuf], out: &Path) -> BuildReport {
    let t0 = Instant::now();
    let mut map: HashMap<String, Vec<model::Entry>> = HashMap::new();
    let mut errors = Vec::new();
    let mut titles = Vec::new();
    for f in files {
        match mdx::load_into(&mut map, &f.to_string_lossy()) {
            Ok((title, _n)) => titles.push(title),
            Err(e) => errors.push(format!("{}: {}", f.file_name().unwrap_or_default().to_string_lossy(), e)),
        }
    }
    let mut items: Vec<(String, model::Entry)> = Vec::with_capacity(map.len());
    for (k, mut v) in map.into_iter() {
        if v.len() == 1 {
            items.push((k, v.remove(0)));
        } else if let Some(first) = v.into_iter().next() {
            items.push((k, first));
        }
    }
    let entries = items.len();
    let bytes = index::build(out, items).unwrap_or(0);
    BuildReport { entries, files: files.len(), bytes, ms: t0.elapsed().as_millis(), errors, titles }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Headless paths: used by the build check and by the self test on any platform.
    if let Some(pos) = args.iter().position(|a| a == "--build-index") {
        let out = PathBuf::from(args.get(pos + 1).cloned().unwrap_or_default());
        let dirs: Vec<PathBuf> = args[pos + 2..].iter().map(PathBuf::from).collect();
        let files = dict_files(&dirs);
        let r = build_index(&files, &out);
        println!("files {} entries {} bytes {} ms {}", r.files, r.entries, r.bytes, r.ms);
        for t in r.titles {
            println!("dict: {}", t);
        }
        for e in r.errors {
            println!("error: {}", e);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--lookup") {
        let idx_path = PathBuf::from(args.get(pos + 1).cloned().unwrap_or_default());
        let word = args.get(pos + 2).cloned().unwrap_or_default();
        let idx = index::Index::open(&idx_path).expect("index");
        println!("count {}", idx.count());
        if let Some(e) = idx.exact(&word) {
            print_entry(&e);
        }
        for (head, e) in idx.prefix(&word, 6) {
            println!("prefix: {} -> {} senses", head, e.senses.len());
        }
        return;
    }

    #[cfg(windows)]
    {
        app::run(args);
        return;
    }

    #[cfg(not(windows))]
    {
        println!("HoverDict {} (headless build: --build-index, --lookup)", VERSION);
    }
}

pub fn print_entry(e: &model::Entry) {
    println!("head: {}  phonetic: {}  ar: {}", e.head, e.phonetic, e.head_ar);
    for (i, s) in e.senses.iter().enumerate() {
        println!("  {}. [{}] {}", i + 1, s.pos, s.text);
        for a in s.ar.iter() {
            println!("     ar: {}", a);
        }
        if !s.example.is_empty() {
            println!("     ex: {}", s.example);
        }
    }
    println!("  src: {}", e.sources.join(" · "));
            }
#![cfg_attr(windows, windows_subsystem = "windows")]
// HoverDict in Rust: one small exe, a prebuilt index on disk, instant search.
// One file, like the .NET build: every part is a module in here.

mod model {
// Entry model and the text rules the dictionary page depends on.
// The behaviour is a port of the .NET HoverDict parser so the printed page
// comes out the same shape: headword, phonetic and part of speech on one line,
// numbered senses as running text, the Arabic of each sense on its own
// right-to-left line, examples in italic, sources last.

pub const AR_SEP: &str = "\u{060C} ";

#[derive(Clone, Default, Debug)]
pub struct Sense {
    pub pos: String,
    pub text: String,
    pub ar: Vec<String>,
    pub example: String,
}

#[derive(Clone, Default, Debug)]
pub struct Entry {
    pub head: String,
    pub phonetic: String,
    pub head_ar: String,
    pub senses: Vec<Sense>,
    pub sources: Vec<String>,
}

impl Entry {
    pub fn add_sense(&mut self, s: Sense) {
        if !s.text.is_empty() {
            for x in self.senses.iter_mut() {
                if !same_def(&x.text, &s.text) {
                    continue;
                }
                if s.text.len() > x.text.len() {
                    x.text = s.text.clone();
                }
                merge_ar(&mut x.ar, &s.ar);
                if x.example.is_empty() {
                    x.example = s.example.clone();
                }
                if x.pos.is_empty() {
                    x.pos = s.pos.clone();
                }
                return;
            }
        }
        self.senses.push(s);
    }

    pub fn add_source(&mut self, src: &str) {
        let src = src.trim();
        if src.is_empty() {
            return;
        }
        if !self.sources.iter().any(|x| x == src) {
            self.sources.push(src.to_string());
        }
    }
}

pub fn is_arabic_char(c: char) -> bool {
    let u = c as u32;
    (0x0600..=0x06FF).contains(&u) || (0x0750..=0x077F).contains(&u) || (0xFB50..=0xFEFF).contains(&u)
}

pub fn is_arabic(s: &str) -> bool {
    s.chars().any(is_arabic_char)
}

// Which way a line reads: a line that is mostly Arabic is laid out right to left,
// a line that is mostly English keeps its brackets and stops left to right even
// when an Arabic word sits inside it. Chosen per line, never per character.
pub fn mostly_arabic(s: &str) -> bool {
    let mut ar = 0i32;
    let mut lat = 0i32;
    for c in s.chars() {
        if is_arabic_char(c) {
            ar += 1;
        } else if c.is_ascii_alphabetic() {
            lat += 1;
        }
    }
    ar > lat
}

// The same word however a source voweled or accented it: Arabic harakat, the
// tatweel and Latin combining marks all go before anything is compared.
pub fn key_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let u = c as u32;
        if (0x0300..=0x036F).contains(&u) || (0x064B..=0x065F).contains(&u) {
            continue;
        }
        if u == 0x0670 || u == 0x0640 || (0x06D6..=0x06ED).contains(&u) {
            continue;
        }
        out.push(c);
    }
    out
}

pub fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in key_text(s.trim()).chars() {
        for l in c.to_lowercase() {
            out.push(l);
        }
    }
    out
}

fn def_key(s: &str) -> String {
    let k = key_text(s).to_lowercase();
    let mut out = String::with_capacity(k.len());
    let mut gap = false;
    for c in k.chars() {
        if c.is_alphanumeric() || c == '\'' || c == '-' {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else if c == ' ' {
            gap = true;
        }
    }
    out.trim().to_string()
}

pub fn same_def(a: &str, b: &str) -> bool {
    let ka = def_key(a);
    let kb = def_key(b);
    if ka.is_empty() || kb.is_empty() {
        return false;
    }
    if ka == kb {
        return true;
    }
    let (short, long) = if ka.len() <= kb.len() { (&ka, &kb) } else { (&kb, &ka) };
    if short.len() < 12 || long.len() > short.len() * 3 {
        return false;
    }
    if !long.starts_with(short.as_str()) {
        return false;
    }
    let rest = &long[short.len()..];
    rest.starts_with(' ') || rest.starts_with(';') || rest.starts_with(',')
}

// A translation is never printed twice on the same line, however a source voweled it.
pub fn merge_ar(into: &mut Vec<String>, more: &[String]) {
    let mut all: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut take = |raw: &str, all: &mut Vec<String>, seen: &mut Vec<String>| {
        for piece in raw.split(['\u{060C}', ',', ';', '\u{061B}']) {
            let t = piece.trim().trim_matches(|c: char| {
                matches!(c, '(' | ')' | '[' | ']' | ':' | '.' | '\u{200f}' | '\u{200e}')
            });
            let t = t.trim();
            if t.is_empty() {
                continue;
            }
            let k = key_text(t);
            if k.is_empty() || seen.iter().any(|x| x == &k) {
                continue;
            }
            seen.push(k);
            all.push(t.to_string());
        }
    };
    for a in into.iter() {
        take(a, &mut all, &mut seen);
    }
    for a in more.iter() {
        take(a, &mut all, &mut seen);
    }
    into.clear();
    if !all.is_empty() {
        into.push(all.join(AR_SEP));
    }
}

fn html_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut j = i + 1;
            let mut ent = String::new();
            while j < chars.len() && chars[j] != ';' && j - i < 10 {
                ent.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' {
                let rep = match ent.as_str() {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    "nbsp" => Some(" ".to_string()),
                    _ => {
                        if let Some(num) = ent.strip_prefix('#') {
                            let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                                u32::from_str_radix(hex, 16).ok()
                            } else {
                                num.parse::<u32>().ok()
                            };
                            code.and_then(char::from_u32).map(|c| c.to_string())
                        } else {
                            None
                        }
                    }
                };
                if let Some(r) = rep {
                    out.push_str(&r);
                    i = j + 1;
                    continue;
                }
            }
            out.push('&');
            i += 1;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

// Markup out, one line per block: the entry text arrives as HTML from an MDX file.
pub fn plain_html(t: &str) -> String {
    let chars: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            let mut j = i + 1;
            let mut name = String::new();
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '/' || chars[j] == '!') {
                name.push(chars[j]);
                j += 1;
            }
            while j < chars.len() && chars[j] != '>' {
                j += 1;
            }
            if j < chars.len() {
                j += 1;
            }
            let n = name.to_lowercase();
            if n == "br" || n == "/div" || n == "/p" || n == "/li" || n == "/tr" || n == "/ol" || n == "/ul" || n == "/h1" || n == "/h2" || n == "/table" {
                out.push('\n');
            }
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    html_decode(&out).trim().to_string()
}

pub fn clean_head(head: &str) -> String {
    if !head.contains('[') && !head.contains(']') {
        return head.to_string();
    }
    let cleaned = head.replace('[', "").replace(']', "");
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        head.to_string()
    } else {
        cleaned
    }
}

pub fn first_pos(text: &str) -> String {
    for raw in text.split('\n') {
        let ln = raw.trim();
        if ln.len() > 2 && ln.starts_with('[') {
            if let Some(c) = ln.find(']') {
                if c > 1 {
                    return ln[1..c].to_string();
                }
            }
        }
    }
    String::new()
}

pub fn first_phonetic(text: &str) -> String {
    for raw in text.split('\n') {
        let ln = raw.trim();
        if ln.len() > 2 && ln.starts_with('/') {
            if let Some(c) = ln[1..].find('/') {
                return ln[..c + 2].to_string();
            }
        }
        if ln.to_lowercase().starts_with("pronunciation") {
            if let Some(a) = ln.find('/') {
                if let Some(b) = ln[a + 1..].find('/') {
                    return ln[a..a + b + 2].to_string();
                }
            }
        }
        if looks_phonetic(ln) {
            return ln.trim_matches(|c: char| c == '/' || c == '[' || c == ']').to_string();
        }
    }
    String::new()
}

// A line that is a pronunciation and nothing else: it carries at least one IPA-only
// letter and no words. Such a line is never a sense.
pub fn looks_phonetic(line: &str) -> bool {
    let t = line.trim().trim_matches(|c: char| c == '/' || c == '[' || c == ']');
    if t.is_empty() || t.len() > 40 || t.split_whitespace().count() > 1 {
        return false;
    }
    let ipa = "\u{02C8}\u{02CC}\u{02D0}\u{0251}\u{0259}\u{026A}\u{028A}\u{028C}\u{0254}\u{025B}\u{00E6}\u{0252}\u{0283}\u{0292}\u{03B8}\u{00F0}\u{014B}\u{0261}\u{0279}\u{027E}\u{03C7}\u{0265}\u{0294}\u{02A4}\u{02A7}\u{025C}\u{0268}\u{0289}\u{026F}\u{0250}\u{0264}";
    if !t.chars().any(|c| ipa.contains(c)) {
        return false;
    }
    t.chars().all(|c| c.is_alphabetic() || ipa.contains(c) || c == '\'' || c == '-' || c == '.' || c == ',')
}

const POS_WORDS: &[&str] = &[
    "n", "v", "adj", "adv", "prep", "pron", "conj", "interj", "int", "num", "art", "part", "aux", "abbr",
    "noun", "verb", "adjective", "adverb", "preposition", "pronoun", "conjunction", "interjection", "phrase",
    "idiom", "prefix", "suffix", "symbol", "plural", "singular", "vt", "vi", "pl", "pp",
];

// A line that is only a part of speech tags the senses after it; it is not a sense.
pub fn pos_only(line: &str) -> Option<String> {
    let t = line.trim().trim_matches(|c: char| c == '[' || c == ']' || c == '(' || c == ')' || c == ':');
    let l = t.to_lowercase();
    let l = l.split(['.', ',', ';']).next().unwrap_or("").trim();
    if l.is_empty() || l.len() > 14 || l.split_whitespace().count() > 2 {
        return None;
    }
    if POS_WORDS.contains(&l) {
        return Some(t.to_string());
    }
    None
}

fn script(c: char) -> u8 {
    let u = c as u32;
    if (0x0600..=0x06FF).contains(&u) || (0x0750..=0x077F).contains(&u) || (0xFB50..=0xFEFF).contains(&u) {
        return 1;
    }
    if c.is_ascii_alphabetic() || (0x00C0..=0x024F).contains(&u) || (0x0370..=0x03FF).contains(&u) {
        return 2;
    }
    0
}

fn clean_part(t: &str) -> String {
    t.replace('\u{200f}', "").replace('\u{200e}', "").trim().to_string()
}

// A line split into runs of one script each: (text, is_arabic).
pub fn runs(line: &str) -> Vec<(String, bool)> {
    let mut res: Vec<(String, bool)> = Vec::new();
    let mut cur_text = String::new();
    let mut cur: u8 = 0;
    for ch in line.chars() {
        let sc = script(ch);
        if sc != 0 {
            if cur == 0 {
                cur = sc;
            } else if sc != cur {
                // A bracket or space at the boundary belongs with the run that follows it,
                // so "(Egyptian)" stays whole. A closing bracket stays with the text it closes.
                let mut cut = cur_text.len();
                while cut > 0 {
                    let tc = cur_text[..cut].chars().last().unwrap();
                    if tc.is_whitespace() || matches!(tc, '(' | '[' | '{' | '"' | '\u{201C}' | '\'') {
                        cut -= tc.len_utf8();
                    } else {
                        break;
                    }
                }
                let carry = cur_text[cut..].to_string();
                let head = cur_text[..cut].to_string();
                cur_text.clear();
                let head = head.trim().to_string();
                if !head.is_empty() {
                    res.push((head, cur == 1));
                }
                cur_text.push_str(&carry);
                cur = sc;
            }
        }
        cur_text.push(ch);
    }
    let t = cur_text.trim().to_string();
    if !t.is_empty() {
        res.push((t, cur == 1));
    }
    res
}

// One source's entry text into numbered senses. Arabic with no English gloss is not
// a sense of its own: it belongs to the sense that follows, otherwise the numbered
// list starts at 2 with a bare Arabic line above it.
pub fn parse_senses(text: &str, src: &str, head: &str) -> (Vec<Sense>, Vec<String>) {
    let mut list: Vec<Sense> = Vec::new();
    let mut leftover: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut pos = first_pos(text);
    let mut cur_example = String::new();
    let head_key = norm(head);
    for raw in text.split('\n') {
        let mut ln = raw.trim().to_string();
        if ln.is_empty() {
            continue;
        }
        // The headword often repeats at the top of the body; it is not a sense.
        if !head_key.is_empty() && norm(&ln) == head_key {
            continue;
        }
        if looks_phonetic(&ln) {
            continue;
        }
        if let Some(p) = pos_only(&ln) {
            pos = p;
            continue;
        }
        let lower = ln.to_lowercase();
        if lower.starts_with("usage examples") || lower.starts_with("pronunciation") {
            continue;
        }
        if ln.starts_with('"') || ln.starts_with("- ") {
            if cur_example.is_empty() {
                cur_example = ln.trim_matches(|c: char| c == '"' || c == ' ' || c == '-' || c == '\u{201C}' || c == '\u{201D}').to_string();
                if let Some(last) = list.last_mut() {
                    if last.example.is_empty() {
                        last.example = cur_example.clone();
                    }
                }
            }
            continue;
        }
        if ln.starts_with('=') {
            continue;
        }
        let mut tag = pos.clone();
        if ln.starts_with('[') {
            if let Some(c) = ln.find(']') {
                tag = ln[1..c].trim().to_string();
                ln = ln[c + 1..].trim().to_string();
                if ln.is_empty() {
                    continue;
                }
            }
        }
        let mut english = String::new();
        let mut arabic: Vec<String> = Vec::new();
        for (t, is_ar) in runs(&ln) {
            if is_ar {
                arabic.push(clean_part(&t));
            } else if english.is_empty() {
                english = clean_part(&t);
            }
        }
        let english = english
            .trim()
            .trim_end_matches(|c: char| matches!(c, ':' | ';' | ',' | '\u{060C}'))
            .trim()
            .to_string();
        let mut ar: Vec<String> = Vec::new();
        for a in arabic.iter() {
            let t = a
                .trim()
                .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '\u{060C}' | ';' | ',' | ':' | '.'))
                .trim();
            if !t.is_empty() && !ar.iter().any(|x| x == t) {
                ar.push(t.to_string());
            }
        }
        if english.is_empty() && ar.is_empty() {
            continue;
        }
        if english.is_empty() {
            pending.extend(ar);
            continue;
        }
        let mut same: Option<usize> = None;
        for (i, x) in list.iter().enumerate() {
            if same_def(&x.text, &english) {
                same = Some(i);
                break;
            }
        }
        if let Some(i) = same {
            if english.len() > list[i].text.len() {
                list[i].text = english;
            }
            let more = ar.clone();
            merge_ar(&mut list[i].ar, &more);
            if list[i].example.is_empty() && !cur_example.is_empty() {
                list[i].example = cur_example.clone();
            }
            continue;
        }
        let mut s = Sense { pos: tag, text: english, ar: Vec::new(), example: String::new() };
        let mut more = pending.clone();
        more.extend(ar);
        merge_ar(&mut s.ar, &more);
        pending.clear();
        list.push(s);
    }
    if !pending.is_empty() {
        if let Some(last) = list.last_mut() {
            merge_ar(&mut last.ar, &pending);
        } else {
            leftover.extend(pending);
        }
    }
    let _ = src;
    (list, leftover)
}
}

mod mdx {
// MDict (.mdx) reader. Ported from the .NET version, including the path that
// matters for the purchased bilingual files: Encrypted="2" only means the
// high bit is set on the key-block index, so the index is rebuilt by walking
// the blocks and nothing has to be registered or unlocked.

use crate::model::{clean_head, plain_html, Entry};
use std::collections::HashMap;

pub struct Mdx {
    pub title: String,
    pub items: Vec<(String, String)>, // (headword, plain text body)
}

fn be(b: &[u8], off: usize, n: usize) -> u64 {
    let mut v: u64 = 0;
    for i in 0..n {
        v = (v << 8) | b[off + i] as u64;
    }
    v
}

fn hdr_attr(hdr: &str, k: &str) -> String {
    let pat = format!("{}=\"", k);
    if let Some(i) = hdr.find(&pat) {
        let rest = &hdr[i + pat.len()..];
        if let Some(j) = rest.find('"') {
            return rest[..j].to_string();
        }
    }
    String::new()
}

fn inflate(b: &[u8], off: usize, len: usize) -> Vec<u8> {
    if off >= b.len() || len == 0 {
        return Vec::new();
    }
    let end = (off + len).min(b.len());
    let slice = &b[off..end];
    if let Ok(v) = miniz_oxide::inflate::decompress_to_vec_zlib(slice) {
        return v;
    }
    if slice.len() > 2 {
        if let Ok(v) = miniz_oxide::inflate::decompress_to_vec(&slice[2..]) {
            return v;
        }
    }
    Vec::new()
}

fn block(b: &[u8], off: usize, comp: usize, _decomp: usize) -> Option<Vec<u8>> {
    if comp < 8 || off + comp > b.len() {
        return None;
    }
    let typ = b[off] as u32 | ((b[off + 1] as u32) << 8);
    let o = off + 8;
    let n = comp - 8;
    match typ {
        0 => Some(b[o..o + n].to_vec()),
        2 => Some(inflate(b, o, n)),
        _ => None,
    }
}

fn adler32(d: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for x in d {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn first_stream(b: &[u8], from: usize, to: usize) -> Option<usize> {
    let to = to.min(b.len());
    let mut i = from;
    while i + 10 < to {
        if b[i] == 2 && b[i + 1] == 0 && b[i + 2] == 0 && b[i + 3] == 0 {
            let s = i + 8;
            if s + 1 < b.len() && b[s] == 0x78 && matches!(b[s + 1], 0x01 | 0x9c | 0xda) {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn block_end(b: &[u8], stream_start: usize, limit: usize, data: &[u8]) -> Option<usize> {
    let ad = adler32(data);
    let (b0, b1, b2, b3) = ((ad >> 24) as u8, (ad >> 16) as u8, (ad >> 8) as u8, ad as u8);
    let limit = limit.min(b.len());
    let mut i = stream_start;
    while i + 4 <= limit {
        if b[i] == b0 && b[i + 1] == b1 && b[i + 2] == b2 && b[i + 3] == b3 {
            return Some(i + 4);
        }
        i += 1;
    }
    None
}

fn decode_str(data: &[u8], off: usize, len: usize, u16enc: bool) -> String {
    let end = (off + len).min(data.len());
    if off >= end {
        return String::new();
    }
    if u16enc {
        let mut v: Vec<u16> = Vec::with_capacity(len / 2);
        let mut i = off;
        while i + 1 < end {
            v.push(u16::from_le_bytes([data[i], data[i + 1]]));
            i += 2;
        }
        String::from_utf16_lossy(&v)
    } else {
        String::from_utf8_lossy(&data[off..end]).to_string()
    }
}

fn parse_keys(data: &[u8], keys: &mut Vec<(u64, String)>, u16enc: bool, nw: usize, tw: usize) {
    let mut pos = 0usize;
    while pos + nw < data.len() {
        let id = be(data, pos, nw);
        pos += nw;
        let mut e = pos;
        if u16enc {
            while e + 1 < data.len() && !(data[e] == 0 && data[e + 1] == 0) {
                e += 2;
            }
        } else {
            while e < data.len() && data[e] != 0 {
                e += 1;
            }
        }
        keys.push((id, decode_str(data, pos, e.saturating_sub(pos), u16enc)));
        pos = e + tw;
    }
}

fn walk(
    b: &[u8],
    p: usize,
    nblocks: usize,
    nentries: usize,
    u16enc: bool,
    keys: &mut Vec<(u64, String)>,
    rec: &mut Vec<u8>,
) -> Result<(), String> {
    let nw = 8usize;
    let tw = if u16enc { 2 } else { 1 };
    let start = first_stream(b, p, p + 8192).ok_or("the key blocks could not be located")?;
    // The record header starts with the record block count and then the entry count,
    // which is the one number in this file we already know, so it is a safe place
    // to cut the key blocks off.
    let mut rp = 0usize;
    let mut i = start;
    while i + 48 < b.len() {
        let n = be(b, i, 8);
        if n > 0 && n <= 100000 && be(b, i + 8, 8) == nentries as u64 {
            rp = i;
            break;
        }
        i += 1;
    }
    if rp == 0 {
        return Err("the record blocks could not be located".into());
    }
    let mut cur = start;
    for _ in 0..nblocks {
        if cur + 8 >= rp {
            break;
        }
        let data = inflate(b, cur + 8, rp - cur - 8);
        if data.is_empty() {
            return Err("a key block did not decompress".into());
        }
        let end = block_end(b, cur + 8, rp, &data).ok_or("a key block has no end")?;
        parse_keys(&data, keys, u16enc, nw, tw);
        cur = end;
    }
    if nentries > 0 && keys.len() != nentries {
        return Err(format!("read {} of {} headwords", keys.len(), nentries));
    }
    let nrb = be(b, rp, 8) as usize;
    let pairs = rp + 32;
    let mut rc = pairs + 16 * nrb;
    if nrb == 0 || rc > b.len() {
        return Err("the record blocks could not be located".into());
    }
    for i in 0..nrb {
        let comp = be(b, pairs + i * 16, 8) as usize;
        if comp <= 8 || rc + comp > b.len() {
            return Err("a record block runs past the end of the file".into());
        }
        let d = inflate(b, rc + 8, comp - 8);
        rec.extend_from_slice(&d);
        rc += comp;
    }
    Ok(())
}

pub fn read_file(path: &str) -> Result<Mdx, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {}", path, e))?;
    if b.len() < 16 {
        return Err("file too short".into());
    }
    let hl = be(&b, 0, 4) as usize;
    if hl == 0 || 4 + hl + 4 > b.len() {
        return Err("bad header".into());
    }
    let hdr = decode_str(&b, 4, hl, true);
    let mut p = 4 + hl + 4;
    let ver: f64 = hdr_attr(&hdr, "GeneratedByEngineVersion").parse().unwrap_or(1.2);
    let v2 = ver >= 2.0;
    let encs = hdr_attr(&hdr, "Encoding").to_uppercase();
    let encr = hdr_attr(&hdr, "Encrypted");
    if encr == "Yes" || encr == "1" {
        return Err("needs a registration code".into());
    }
    let u16enc = encs == "UTF-16" || encs == "UTF-16LE";
    if !(encs.is_empty() || encs == "UTF-8" || u16enc) {
        return Err(format!("encoding {}", encs));
    }
    let tw = if u16enc { 2 } else { 1 };
    let nw = if v2 { 8 } else { 4 };
    if p + 5 * nw > b.len() {
        return Err("bad header".into());
    }
    let nblocks = be(&b, p, nw) as usize;
    p += nw;
    let nentries = be(&b, p, nw) as usize;
    p += nw;
    let info_raw = be(&b, p, nw) as usize;
    p += nw;
    let info_size = be(&b, p, nw) as usize;
    p += nw;
    let blocks_size = be(&b, p, nw) as usize;
    p += nw;
    if v2 {
        p += 4;
    }
    let mut info: Option<Vec<u8>> = None;
    if v2 {
        info = block(&b, p, info_size, 0);
    } else if p + info_size <= b.len() {
        info = Some(b[p..p + info_size].to_vec());
    }
    let have_info = match &info {
        Some(i) => info_raw == 0 || i.len() == info_raw,
        None => false,
    };
    p += info_size;

    let mut keys: Vec<(u64, String)> = Vec::new();
    let mut rec: Vec<u8> = Vec::new();

    if !have_info {
        walk(&b, p, nblocks, nentries, u16enc, &mut keys, &mut rec)?;
    } else {
        let info = info.unwrap();
        let key_start = p;
        let mut q = 0usize;
        let mut blocks: Vec<(usize, usize)> = Vec::new();
        for _ in 0..nblocks {
            q += nw;
            for _ in 0..2 {
                if v2 {
                    if q + 2 > info.len() {
                        return Err("bad index".into());
                    }
                    let fl = be(&info, q, 2) as usize;
                    q += 2 + fl * tw + tw;
                } else {
                    if q >= info.len() {
                        return Err("bad index".into());
                    }
                    let fl = info[q] as usize;
                    q += 1 + fl * tw;
                }
            }
            if q + 2 * nw > info.len() {
                return Err("bad index".into());
            }
            let comp = be(&info, q, nw) as usize;
            q += nw;
            let dec = be(&info, q, nw) as usize;
            q += nw;
            blocks.push((comp, dec));
        }
        for (comp, dec) in blocks {
            if let Some(data) = block(&b, p, comp, dec) {
                parse_keys(&data, &mut keys, u16enc, nw, tw);
            }
            p += comp;
        }
        p = key_start + blocks_size;
        if p + nw > b.len() {
            return Err("bad record header".into());
        }
        let nrb = be(&b, p, nw) as usize;
        p += nw * 4;
        let mut rinfo: Vec<(usize, usize)> = Vec::new();
        for _ in 0..nrb {
            if p + 2 * nw > b.len() {
                break;
            }
            let comp = be(&b, p, nw) as usize;
            p += nw;
            let dec = be(&b, p, nw) as usize;
            p += nw;
            rinfo.push((comp, dec));
        }
        for (comp, dec) in rinfo {
            if let Some(d) = block(&b, p, comp, dec) {
                rec.extend_from_slice(&d);
            }
            p += comp;
        }
    }

    let mut title = hdr_attr(&hdr, "Title");
    if title.is_empty() || title.len() > 120 || title.contains('<') {
        title = std::path::Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
    }

    let mut items: Vec<(String, String)> = Vec::with_capacity(keys.len());
    for i in 0..keys.len() {
        let s = keys[i].0 as usize;
        let e = if i + 1 < keys.len() { keys[i + 1].0 as usize } else { rec.len() };
        if s >= e || e > rec.len() {
            continue;
        }
        let mut text = decode_str(&rec, s, e - s, u16enc);
        text = text
            .trim_matches(|c: char| c == '\0' || c == '\r' || c == '\n' || c == ' ')
            .to_string();
        if let Some(rest) = text.strip_prefix("@@@LINK=") {
            text = format!("See: {}", rest.trim());
        }
        let head = clean_head(&keys[i].1);
        let mut body = plain_html(&text);
        let bracket_raw = format!("[{}]", keys[i].1);
        let bracket_head = format!("[{}]", head);
        if body.to_lowercase().starts_with(&bracket_raw.to_lowercase()) {
            body = body[bracket_raw.len()..].to_string();
        } else if body.to_lowercase().starts_with(&bracket_head.to_lowercase()) {
            body = body[bracket_head.len()..].to_string();
        }
        let body = body
            .trim_start_matches(|c: char| c == ' ' || c == '|' || c == '-' || c == '\r' || c == '\n' || c == '\u{A0}')
            .to_string();
        if head.trim().is_empty() || body.trim().is_empty() {
            continue;
        }
        items.push((head.trim().to_string(), body));
    }
    Ok(Mdx { title, items })
}

// Loads one MDX file into the map of normalised headword -> entries.
pub fn load_into(map: &mut HashMap<String, Vec<Entry>>, path: &str) -> Result<(String, usize), String> {
    let m = read_file(path)?;
    let mut added = 0usize;
    for (head, body) in m.items.iter() {
        let (senses, leftover) = crate::model::parse_senses(body, &m.title, head);
        let mut e = Entry {
            head: head.clone(),
            phonetic: crate::model::first_phonetic(body),
            head_ar: String::new(),
            senses,
            sources: Vec::new(),
        };
        e.add_source(&m.title);
        if e.senses.is_empty() && !leftover.is_empty() {
            e.head_ar = leftover.join(crate::model::AR_SEP);
        }
        if e.senses.is_empty() && e.head_ar.is_empty() && e.phonetic.is_empty() {
            continue;
        }
        added += 1;
        let key = crate::model::norm(head);
        let list = map.entry(key).or_default();
        if let Some(first) = list.first_mut() {
            for s in e.senses.iter() {
                first.add_sense(s.clone());
            }
            for src in e.sources.iter() {
                first.add_source(src);
            }
            if first.phonetic.is_empty() {
                first.phonetic = e.phonetic;
            }
            if first.head_ar.is_empty() {
                first.head_ar = e.head_ar;
            }
        } else {
            list.push(e);
        }
    }
    Ok((m.title, added))
}
}

mod index {
// The prebuilt index: one file on disk, memory-mapped, never rebuilt at startup.
//
// Layout: a 32 byte header, a sorted key table (one fixed-size row per headword),
// the key bytes, then the entry records. A lookup is a binary search over the key
// table; the record is decoded only for the headword actually shown.

use crate::model::{norm, Entry, Sense};
use memmap2::Mmap;
use std::fs::File;
use std::io::Write;

const MAGIC: &[u8; 8] = b"HOVRDIX1";
const ROW: usize = 14;

pub struct Index {
    mm: Mmap,
    pub n: u32,
    tbl: usize,
    kblob: usize,
    recs: usize,
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

impl Index {
    pub fn open(path: &std::path::Path) -> Option<Index> {
        let f = File::open(path).ok()?;
        let mm = unsafe { Mmap::map(&f).ok()? };
        if mm.len() < 32 || &mm[0..8] != MAGIC {
            return None;
        }
        let n = u32_at(&mm, 12);
        let tbl = u32_at(&mm, 16) as usize;
        let kblob = u32_at(&mm, 20) as usize;
        let recs = u32_at(&mm, 24) as usize;
        if tbl + (n as usize) * ROW > mm.len() || recs > mm.len() {
            return None;
        }
        Some(Index { mm, n, tbl, kblob, recs })
    }

    fn key(&self, i: usize) -> &[u8] {
        let o = self.tbl + i * ROW;
        let off = u32_at(&self.mm, o) as usize + self.kblob;
        let len = u16_at(&self.mm, o + 4) as usize;
        &self.mm[off..off + len]
    }

    fn rec(&self, i: usize) -> &[u8] {
        let o = self.tbl + i * ROW;
        let off = u32_at(&self.mm, o + 6) as usize + self.recs;
        let len = u32_at(&self.mm, o + 10) as usize;
        &self.mm[off..off + len]
    }

    // First row whose key is >= q.
    fn lower_bound(&self, q: &[u8]) -> usize {
        let (mut lo, mut hi) = (0usize, self.n as usize);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.key(mid) < q {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn exact(&self, q: &str) -> Option<Entry> {
        let k = norm(q);
        let i = self.lower_bound(k.as_bytes());
        if i < self.n as usize && self.key(i) == k.as_bytes() {
            Some(decode_rec(self.rec(i)))
        } else {
            None
        }
    }

    // Headwords that start with what has been typed, shortest first.
    pub fn prefix(&self, q: &str, want: usize) -> Vec<(String, Entry)> {
        let k = norm(q);
        let mut out: Vec<(String, Entry)> = Vec::new();
        if k.is_empty() {
            return out;
        }
        let mut i = self.lower_bound(k.as_bytes());
        let mut seen = 0usize;
        while i < self.n as usize {
            let key = self.key(i);
            if !key.starts_with(k.as_bytes()) {
                break;
            }
            seen += 1;
            if key.len() != k.len() {
                out.push((String::from_utf8_lossy(key).to_string(), decode_rec(self.rec(i))));
            }
            if seen >= want * 6 {
                break;
            }
            i += 1;
        }
        out.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
        out.truncate(want);
        out
    }

    pub fn count(&self) -> u32 {
        self.n
    }
}

fn clean(s: &str) -> String {
    s.replace('\n', " ").replace('\x1f', " ").replace('\x1e', " ").trim().to_string()
}

fn encode_rec(e: &Entry) -> String {
    let mut out = String::new();
    out.push_str(&clean(&e.head));
    out.push('\x1f');
    out.push_str(&clean(&e.phonetic));
    out.push('\x1f');
    out.push_str(&clean(&e.head_ar));
    out.push('\n');
    for s in e.senses.iter() {
        out.push_str(&clean(&s.pos));
        out.push('\x1f');
        out.push_str(&clean(&s.text));
        out.push('\x1f');
        out.push_str(&clean(&s.ar.join(" ")));
        out.push('\x1f');
        out.push_str(&clean(&s.example));
        out.push('\n');
    }
    out.push_str("S\x1f");
    out.push_str(&e.sources.iter().map(|x| clean(x)).collect::<Vec<_>>().join("\x1f"));
    out
}

fn decode_rec(b: &[u8]) -> Entry {
    let text = String::from_utf8_lossy(b);
    let mut lines = text.split('\n');
    let mut e = Entry::default();
    if let Some(first) = lines.next() {
        let f: Vec<&str> = first.split('\x1f').collect();
        e.head = f.first().unwrap_or(&"").to_string();
        e.phonetic = f.get(1).unwrap_or(&"").to_string();
        e.head_ar = f.get(2).unwrap_or(&"").to_string();
    }
    for ln in lines {
        if let Some(rest) = ln.strip_prefix("S\x1f") {
            e.sources = rest.split('\x1f').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
            continue;
        }
        let f: Vec<&str> = ln.split('\x1f').collect();
        let ar = f.get(2).unwrap_or(&"").to_string();
        e.senses.push(Sense {
            pos: f.first().unwrap_or(&"").to_string(),
            text: f.get(1).unwrap_or(&"").to_string(),
            ar: if ar.is_empty() { Vec::new() } else { vec![ar] },
            example: f.get(3).unwrap_or(&"").to_string(),
        });
    }
    e
}

// Writes the index. Entries arrive as (normalised key, entry).
pub fn build(path: &std::path::Path, mut items: Vec<(String, Entry)>) -> std::io::Result<u64> {
    items.retain(|(k, e)| !k.is_empty() && (!e.senses.is_empty() || !e.head_ar.is_empty() || !e.phonetic.is_empty()));
    items.sort_by(|a, b| a.0.cmp(&b.0));
    items.dedup_by(|a, b| a.0 == b.0);

    let n = items.len();
    let mut kblob: Vec<u8> = Vec::with_capacity(n * 8);
    let mut recs: Vec<u8> = Vec::with_capacity(n * 160);
    let mut tbl: Vec<u8> = Vec::with_capacity(n * ROW);
    for (k, e) in items.iter() {
        let kb = k.as_bytes();
        let koff = kblob.len() as u32;
        kblob.extend_from_slice(kb);
        let r = encode_rec(e).into_bytes();
        let roff = recs.len() as u32;
        recs.extend_from_slice(&r);
        tbl.extend_from_slice(&koff.to_le_bytes());
        tbl.extend_from_slice(&(kb.len() as u16).to_le_bytes());
        tbl.extend_from_slice(&roff.to_le_bytes());
        tbl.extend_from_slice(&(r.len() as u32).to_le_bytes());
    }
    let tbl_off = 32usize;
    let kblob_off = tbl_off + tbl.len();
    let recs_off = kblob_off + kblob.len();
    let mut out: Vec<u8> = Vec::with_capacity(recs_off + recs.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&(tbl_off as u32).to_le_bytes());
    out.extend_from_slice(&(kblob_off as u32).to_le_bytes());
    out.extend_from_slice(&(recs_off as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&tbl);
    out.extend_from_slice(&kblob);
    out.extend_from_slice(&recs);

    let tmp = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&out)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(out.len() as u64)
}
}

#[cfg(windows)]
mod ui {
// Painting and page layout: the printed dictionary page, drawn with GDI text so
// Arabic is shaped and laid out by Windows itself, one direction per paragraph.

use crate::model::{mostly_arabic, Entry};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

pub struct Theme {
    pub bg: COLORREF,
    pub card: COLORREF,
    pub sep: COLORREF,
    pub dim: COLORREF,
    pub head: COLORREF,
    pub pos: COLORREF,
    pub trans: COLORREF,
    pub text: COLORREF,
    pub field: COLORREF,
    pub ui: COLORREF,
    pub accent: COLORREF,
}

pub const DARK: Theme = Theme {
    bg: COLORREF(30 | (33 << 8) | (40 << 16)),
    card: COLORREF(38 | (42 << 8) | (51 << 16)),
    sep: COLORREF(55 | (60 << 8) | (72 << 16)),
    dim: COLORREF(140 | (146 << 8) | (160 << 16)),
    head: COLORREF(255 | (200 << 8) | (87 << 16)),
    pos: COLORREF(97 | (175 << 8) | (239 << 16)),
    trans: COLORREF(152 | (215 << 8) | (130 << 16)),
    text: COLORREF(225 | (228 << 8) | (235 << 16)),
    field: COLORREF(46 | (50 << 8) | (60 << 16)),
    ui: COLORREF(255 | (255 << 8) | (255 << 16)),
    accent: COLORREF(52 | (120 << 8) | (246 << 16)),
};

#[derive(Clone)]
pub struct Run {
    pub s: String,
    pub pt: f32,
    pub weight: i32,
    pub italic: bool,
    pub color: COLORREF,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Para,
    Row,
    Pair,
    Rule,
    Space,
}

#[derive(Clone)]
pub struct Para {
    pub runs: Vec<Run>,
    pub indent: i32,
    pub gap: i32,
    pub rtl: bool,
    pub kind: Kind,
}

pub struct Painter {
    pub hdc: HDC,
    pub dpi: i32,
    fonts: Vec<(i32, i32, bool, HFONT)>,
    brushes: Vec<(COLORREF, HBRUSH)>,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl Painter {
    pub fn new(hdc: HDC) -> Painter {
        let mut dpi = 96;
        unsafe {
            let screen = GetDC(None);
            if !screen.is_invalid() {
                dpi = GetDeviceCaps(screen, LOGPIXELSY);
                ReleaseDC(None, screen);
            }
        }
        if dpi <= 0 {
            dpi = 96;
        }
        Painter { hdc, dpi, fonts: Vec::new(), brushes: Vec::new() }
    }

    pub fn px(&self, pt: f32) -> i32 {
        ((pt * self.dpi as f32 / 72.0) + 0.5) as i32
    }

    pub fn font_handle(&mut self, pt: f32, weight: i32, italic: bool) -> HFONT {
        self.font(pt, weight, italic)
    }

    fn font(&mut self, pt: f32, weight: i32, italic: bool) -> HFONT {
        let key = (self.px(pt), weight, italic);
        for (p, w, i, h) in self.fonts.iter() {
            if (*p, *w, *i) == key {
                return *h;
            }
        }
        let h = unsafe {
            CreateFontW(
                -key.0,
                0,
                0,
                0,
                weight,
                if italic { 1u32 } else { 0u32 },
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_TT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
                PCWSTR(wide("Segoe UI").as_ptr()),
            )
        };
        self.fonts.push((key.0, weight, italic, h));
        h
    }

    pub fn brush(&mut self, c: COLORREF) -> HBRUSH {
        for (cc, b) in self.brushes.iter() {
            if *cc == c {
                return *b;
            }
        }
        let b = unsafe { CreateSolidBrush(c) };
        self.brushes.push((c, b));
        b
    }

    pub fn fill(&mut self, r: RECT, c: COLORREF) {
        let b = self.brush(c);
        unsafe {
            FillRect(self.hdc, &r, b);
        }
    }

    pub fn hline(&mut self, x1: i32, x2: i32, y: i32, c: COLORREF) {
        let b = self.brush(c);
        let r = RECT { left: x1, top: y, right: x2, bottom: y + 1 };
        unsafe {
            FillRect(self.hdc, &r, b);
        }
    }

    // A stroked line through the points, for the icons: one weight everywhere, no bitmaps.
    pub fn stroke(&mut self, pts: &[(i32, i32)], w: i32, c: COLORREF) {
        if pts.len() < 2 {
            return;
        }
        unsafe {
            let pen = CreatePen(PS_SOLID, w, c);
            let old = SelectObject(self.hdc, pen);
            let _ = MoveToEx(self.hdc, pts[0].0, pts[0].1, None);
            for q in pts.iter().skip(1) {
                let _ = LineTo(self.hdc, q.0, q.1);
            }
            SelectObject(self.hdc, old);
            let _ = DeleteObject(pen);
        }
    }

    // An open circle: the pen draws it, the inside is left alone.
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, w: i32, c: COLORREF) {
        unsafe {
            let pen = CreatePen(PS_SOLID, w, c);
            let old = SelectObject(self.hdc, pen);
            let brush = GetStockObject(NULL_BRUSH);
            let ob = SelectObject(self.hdc, brush);
            let _ = Ellipse(self.hdc, cx - r, cy - r, cx + r, cy + r);
            SelectObject(self.hdc, ob);
            SelectObject(self.hdc, old);
            let _ = DeleteObject(pen);
        }
    }

    pub fn vline(&mut self, x: i32, y1: i32, y2: i32, c: COLORREF) {
        let b = self.brush(c);
        let r = RECT { left: x, top: y1, right: x + 1, bottom: y2 };
        unsafe {
            FillRect(self.hdc, &r, b);
        }
    }

    // A sense and its Arabic on one line: the English from the left, the Arabic
    // against the right edge, so a translation always reads with its own sense.
    fn pair_split(&mut self, runs: &[Run], w: i32, gap: i32) -> Option<(i32, i32)> {
        if runs.len() < 2 {
            return None;
        }
        let rw = self.measure_run(&runs[runs.len() - 1]);
        if rw > (w * 62) / 100 {
            return None;
        }
        Some((rw, (w - rw - gap).max(80)))
    }

    pub fn measure_pair(&mut self, runs: &[Run], w: i32, gap: i32) -> i32 {
        match self.pair_split(runs, w, gap) {
            Some((rw, lw)) => {
                let lrtl = mostly_arabic(&runs[0].s);
                let hl = self.measure_para(&runs[0], lw, lrtl);
                let hr = self.measure_para(&runs[runs.len() - 1], rw + 4, true);
                hl.max(hr)
            }
            None => {
                let mut h = 0;
                for r in runs.iter() {
                    let rtl = mostly_arabic(&r.s);
                    h += self.measure_para(r, w, rtl);
                }
                h
            }
        }
    }

    pub fn pair(&mut self, runs: &[Run], x: i32, y: i32, w: i32, gap: i32) -> i32 {
        match self.pair_split(runs, w, gap) {
            Some((rw, lw)) => {
                let l = runs[0].clone();
                let r = runs[runs.len() - 1].clone();
                let lrtl = mostly_arabic(&l.s);
                let hl = self.para(&l, x, y, lw, lrtl);
                let hr = self.para(&r, x + w - rw - 4, y, rw + 4, true);
                hl.max(hr)
            }
            None => {
                let mut h = 0;
                for r in runs.iter() {
                    let rtl = mostly_arabic(&r.s);
                    h += self.para(r, x, y + h, w, rtl);
                }
                h
            }
        }
    }

    // One wrapped paragraph. Returns the height it took.
    pub fn para(&mut self, r: &Run, x: i32, y: i32, w: i32, rtl: bool) -> i32 {
        // An empty run has no buffer to hand to DrawTextW: the pointer would be
        // dangling and the call could take the whole window down.
        if r.s.is_empty() {
            return 0;
        }
        let f = self.font(r.pt, r.weight, r.italic);
        let mut text = wide(&r.s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            SetTextColor(self.hdc, r.color);
            SetBkMode(self.hdc, TRANSPARENT);
            // Measure on its own rect: measuring rewrites the rect, and drawing into
            // the rewritten one squeezes the line, which is what broke right alignment.
            let mut calc = RECT { left: x, top: y, right: x + w, bottom: y };
            let mut flags = DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
            if rtl {
                flags |= DT_RTLREADING | DT_RIGHT;
            }
            DrawTextW(self.hdc, &mut text, &mut calc, flags);
            let h = calc.bottom - calc.top;
            let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let mut flags2 = DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
            if rtl {
                flags2 |= DT_RTLREADING | DT_RIGHT;
            }
            DrawTextW(self.hdc, &mut text, &mut rc, flags2);
            SelectObject(self.hdc, old);
            h
        }
    }

    // Several runs on one line, left to right, each measured on its own.
    pub fn row(&mut self, runs: &[Run], x: i32, y: i32, gap: i32) -> (i32, i32) {
        let mut cx = x;
        let mut h = 0;
        for (i, r) in runs.iter().enumerate() {
            if i > 0 {
                cx += gap;
            }
            let w = self.measure_run(r);
            let f = self.font(r.pt, r.weight, r.italic);
            let mut text = wide(&r.s);
            unsafe {
                let old = SelectObject(self.hdc, f);
                SetTextColor(self.hdc, r.color);
                SetBkMode(self.hdc, TRANSPARENT);
                let mut rc = RECT { left: cx, top: y, right: cx + w + 8, bottom: y };
                DrawTextW(self.hdc, &mut text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                let hh = rc.bottom - rc.top;
                if hh > h {
                    h = hh;
                }
                let mut rc2 = RECT { left: cx, top: y, right: cx + w + 8, bottom: y + hh };
                DrawTextW(self.hdc, &mut text, &mut rc2, DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(self.hdc, old);
            }
            cx += w;
        }
        (cx - x, h)
    }

    pub fn measure_run(&mut self, r: &Run) -> i32 {
        if r.s.is_empty() {
            return 0;
        }
        let f = self.font(r.pt, r.weight, r.italic);
        let mut text = wide(&r.s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            DrawTextW(self.hdc, &mut text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(self.hdc, old);
            rc.right - rc.left
        }
    }

    // Height a paragraph takes at this width.
    pub fn measure_para(&mut self, r: &Run, w: i32, rtl: bool) -> i32 {
        if r.s.is_empty() {
            return 0;
        }
        let f = self.font(r.pt, r.weight, r.italic);
        let mut text = wide(&r.s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            let mut rc = RECT { left: 0, top: 0, right: w, bottom: 0 };
            let mut flags = DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
            if rtl {
                flags |= DT_RTLREADING;
            }
            DrawTextW(self.hdc, &mut text, &mut rc, flags);
            SelectObject(self.hdc, old);
            rc.bottom - rc.top
        }
    }

    pub fn measure_text(&mut self, s: &str, pt: f32, weight: i32, italic: bool) -> (i32, i32) {
        if s.is_empty() {
            return (0, self.px(pt) as i32);
        }
        let f = self.font(pt, weight, italic);
        let mut text = wide(s);
        unsafe {
            let old = SelectObject(self.hdc, f);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            DrawTextW(self.hdc, &mut text, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(self.hdc, old);
            (rc.right - rc.left, rc.bottom - rc.top)
        }
    }

    pub fn text_at(&mut self, s: &str, x: i32, y: i32, pt: f32, weight: i32, italic: bool, color: COLORREF, rtl: bool) {
        let r = Run { s: s.to_string(), pt, weight, italic, color };
        let w = self.measure_run(&r) + 4;
        let _ = self.para(&r, x, y, w, rtl);
    }
}

// The dictionary page: headword in bold, the phonetic and the part of speech on the
// same line, numbered senses as running text, the Arabic of each sense on its own
// right-to-left line under it, examples in italic, sources small and grey.
pub fn page(entry: &Entry, max_senses: usize, t: &Theme) -> Vec<Para> {
    let mut out: Vec<Para> = Vec::new();
    let mut head_runs: Vec<Run> = vec![Run {
        s: entry.head.clone(),
        pt: 15.5,
        weight: 700,
        italic: false,
        color: t.head,
    }];
    if !entry.phonetic.is_empty() {
        head_runs.push(Run { s: entry.phonetic.clone(), pt: 10.5, weight: 400, italic: false, color: t.dim });
    }
    let mut pos_all: Vec<String> = Vec::new();
    for s in entry.senses.iter() {
        if !s.pos.is_empty() && !pos_all.iter().any(|x| x == &s.pos) {
            pos_all.push(s.pos.clone());
        }
    }
    if !pos_all.is_empty() {
        head_runs.push(Run { s: pos_all.join(", "), pt: 10.5, weight: 700, italic: false, color: t.pos });
    }
    out.push(Para { runs: head_runs, indent: 0, gap: 2, rtl: false, kind: Kind::Row });

    if entry.senses.is_empty() && entry.head_ar.is_empty() {
        out.push(Para {
            runs: vec![Run { s: "no definition in the installed dictionaries".into(), pt: 10.5, weight: 400, italic: true, color: t.dim }],
            indent: 2,
            gap: 2,
            rtl: false,
            kind: Kind::Para,
        });
        return out;
    }

    // Arabic that arrived with no English sense sits under the headword.
    if !entry.head_ar.is_empty() {
        out.push(Para {
            runs: vec![Run { s: entry.head_ar.clone(), pt: 14.0, weight: 400, italic: false, color: t.trans }],
            indent: 26,
            gap: 8,
            rtl: mostly_arabic(&entry.head_ar),
            kind: Kind::Para,
        });
    }

    let mut i = 0;
    for s in entry.senses.iter().take(max_senses) {
        i += 1;
        let ar: Vec<String> = s.ar.iter().filter(|a| !a.is_empty()).cloned().collect();
        if !s.text.is_empty() {
            let text = format!("{}.\u{200E}  {}", i, s.text);
            let en = Run { s: text.clone(), pt: 12.0, weight: 400, italic: false, color: t.text };
            if ar.is_empty() {
                out.push(Para {
                    runs: vec![en],
                    indent: 0,
                    gap: 12,
                    rtl: mostly_arabic(&text),
                    kind: Kind::Para,
                });
            } else {
                // The Arabic sits beside its own sense, on the same line.
                out.push(Para {
                    runs: vec![
                        en,
                        Run { s: ar.join(" "), pt: 14.0, weight: 400, italic: false, color: t.trans },
                    ],
                    indent: 0,
                    gap: 12,
                    rtl: false,
                    kind: Kind::Pair,
                });
            }
        } else if !ar.is_empty() {
            out.push(Para {
                runs: vec![Run { s: ar.join(" "), pt: 14.0, weight: 400, italic: false, color: t.trans }],
                indent: 26,
                gap: 3,
                rtl: true,
                kind: Kind::Para,
            });
        }
        if !s.example.is_empty() {
            out.push(Para {
                runs: vec![Run {
                    s: format!("\u{201C}{}\u{201D}", s.example),
                    pt: 11.0,
                    weight: 400,
                    italic: true,
                    color: t.dim,
                }],
                indent: 34,
                gap: 3,
                rtl: mostly_arabic(&s.example),
                kind: Kind::Para,
            });
        }
    }
    if entry.senses.len() > max_senses {
        out.push(Para {
            runs: vec![Run {
                s: format!("+ {} more in the main window", entry.senses.len() - max_senses),
                pt: 10.0,
                weight: 400,
                italic: false,
                color: t.dim,
            }],
            indent: 0,
            gap: 2,
            rtl: false,
            kind: Kind::Para,
        });
    }
    let src = entry.sources.join(" \u{00B7} ");
    if !src.is_empty() {
        out.push(Para {
            runs: vec![Run { s: src, pt: 9.0, weight: 400, italic: false, color: t.dim }],
            indent: 0,
            gap: 6,
            rtl: false,
            kind: Kind::Para,
        });
    }
    out
}
}

#[cfg(windows)]
mod store {
// Portable state: settings, the lookup history, and the shared saved-word file the
// other dictionary apps on this machine already use.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Settings {
    pub dwell_ms: i64,
    pub hover: bool,
    pub zoom: f32,
    pub width: i32,
    pub height: i32,
    pub trigger: u8,
    pub lang: u8,
    pub panel: u8,
    pub online_defs: bool,
    pub pronounce_auto: bool,
    pub popup_font: String,
    pub popup_size: i32,
    pub popup_color: u8,
    pub compact_popup: bool,
    pub compact_window: bool,
    pub use_online: bool,
    pub ocr: bool,
    pub start_windows: bool,
    pub theme: u8,
    pub voice: u8,
    pub speech_rate: i32,
    pub audio_dir: String,
    pub tts_cmd: String,
    pub pins: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dwell_ms: 450,
            hover: true,
            zoom: 1.0,
            width: 980,
            height: 760,
            trigger: 0,
            lang: 0,
            panel: 0,
            online_defs: false,
            pronounce_auto: true,
            popup_font: "Segoe UI".to_string(),
            popup_size: 100,
            popup_color: 0,
            compact_popup: false,
            compact_window: false,
            use_online: false,
            ocr: true,
            start_windows: false,
            theme: 0,
            voice: 0,
            speech_rate: 0,
            audio_dir: String::new(),
            tts_cmd: String::new(),
            pins: Vec::new(),
        }
    }
}

fn json_get<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{}\"", key);
    let i = s.find(&pat)?;
    let rest = &s[i + pat.len()..];
    let c = rest.find(':')?;
    let rest = rest[c + 1..].trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let e = stripped.find('"')?;
        return Some(&stripped[..e]);
    }
    let e = rest.find(|c: char| c == ',' || c == '}' || c == '\n').unwrap_or(rest.len());
    Some(rest[..e].trim())
}

fn json_bool(s: &str, key: &str) -> Option<bool> {
    json_get(s, key).map(|v| v == "true" || v == "1")
}

fn json_num<T: std::str::FromStr>(s: &str, key: &str) -> Option<T> {
    json_get(s, key).and_then(|x| x.parse().ok())
}

pub fn load_settings(dir: &Path) -> Settings {
    let mut s = Settings::default();
    let p = dir.join("hoverdict.json");
    if let Ok(t) = std::fs::read_to_string(&p) {
        if let Some(v) = json_num(&t, "dwell_ms") { s.dwell_ms = v; }
        if let Some(v) = json_bool(&t, "hover") { s.hover = v; }
        if let Some(v) = json_num(&t, "zoom") { s.zoom = v; }
        if let Some(v) = json_num(&t, "width") { s.width = v; }
        if let Some(v) = json_num(&t, "height") { s.height = v; }
        if let Some(v) = json_num(&t, "trigger") { s.trigger = v; }
        if let Some(v) = json_num(&t, "lang") { s.lang = v; }
        if let Some(v) = json_num(&t, "panel") { s.panel = v; }
        if let Some(v) = json_bool(&t, "online_defs") { s.online_defs = v; }
        if let Some(v) = json_bool(&t, "pronounce_auto") { s.pronounce_auto = v; }
        if let Some(v) = json_get(&t, "popup_font") { s.popup_font = v.to_string(); }
        if let Some(v) = json_num(&t, "popup_size") { s.popup_size = v; }
        if let Some(v) = json_num(&t, "popup_color") { s.popup_color = v; }
        if let Some(v) = json_bool(&t, "compact_popup") { s.compact_popup = v; }
        if let Some(v) = json_bool(&t, "compact_window") { s.compact_window = v; }
        if let Some(v) = json_bool(&t, "use_online") { s.use_online = v; }
        if let Some(v) = json_bool(&t, "ocr") { s.ocr = v; }
        if let Some(v) = json_bool(&t, "start_windows") { s.start_windows = v; }
        if let Some(v) = json_num(&t, "theme") { s.theme = v; }
        if let Some(v) = json_num(&t, "voice") { s.voice = v; }
        if let Some(v) = json_num(&t, "speech_rate") { s.speech_rate = v; }
        if let Some(v) = json_get(&t, "audio_dir") { s.audio_dir = v.to_string(); }
        if let Some(v) = json_get(&t, "tts_cmd") { s.tts_cmd = v.to_string(); }
        s.pins = crate::app::dictpaths::json_strings_after(&t, "pins");
    }
    s
}

pub fn save_settings(dir: &Path, s: &Settings) {
    let p = dir.join("hoverdict.json");
    let mut pins = String::new();
    for (i, pin) in s.pins.iter().enumerate() {
        if i > 0 {
            pins.push_str(", ");
        }
        pins.push_str(&format!("\"{}\"", esc(pin)));
    }
    let t = format!(
        "{{\n  \"dwell_ms\": {},\n  \"hover\": {},\n  \"zoom\": {},\n  \"width\": {},\n  \"height\": {},\n  \"trigger\": {},\n  \"lang\": {},\n  \"panel\": {},\n  \"online_defs\": {},\n  \"pronounce_auto\": {},\n  \"popup_font\": \"{}\",\n  \"popup_size\": {},\n  \"popup_color\": {},\n  \"compact_popup\": {},\n  \"compact_window\": {},\n  \"use_online\": {},\n  \"ocr\": {},\n  \"start_windows\": {},\n  \"theme\": {},\n  \"voice\": {},\n  \"speech_rate\": {},\n  \"audio_dir\": \"{}\",\n  \"tts_cmd\": \"{}\",\n  \"pins\": [{}]\n}}\n",
        s.dwell_ms, s.hover, s.zoom, s.width, s.height, s.trigger, s.lang, s.panel,
        s.online_defs, s.pronounce_auto, esc(&s.popup_font), s.popup_size, s.popup_color,
        s.compact_popup, s.compact_window, s.use_online, s.ocr, s.start_windows, s.theme,
        s.voice, s.speech_rate, esc(&s.audio_dir), esc(&s.tts_cmd), pins
    );
    let _ = std::fs::write(p, t);
}

pub fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out
}

// ---- saved words: the portable saved.tsv in the data folder ----

pub fn favs_path(dir: &Path) -> PathBuf {
    dir.join("saved.tsv")
}

pub fn load_favs(dir: &Path) -> Vec<crate::app::Fav> {
    let mut out = Vec::new();
    if let Ok(t) = std::fs::read_to_string(favs_path(dir)) {
        for line in t.lines() {
            let mut p = line.split('\t');
            let word = p.next().unwrap_or("").trim();
            if word.is_empty() {
                continue;
            }
            let meaning = p.next().unwrap_or("").trim().to_string();
            let saved = p.next().unwrap_or("").trim().to_string();
            out.push(crate::app::Fav { word: word.to_string(), meaning, saved });
        }
    }
    out
}

pub fn save_favs(dir: &Path, favs: &[crate::app::Fav]) {
    let mut t = String::new();
    for f in favs.iter() {
        t.push_str(&format!(
            "{}\t{}\t{}\n",
            f.word.replace('\t', " "),
            f.meaning.replace('\t', " ").replace('\n', " "),
            f.saved
        ));
    }
    let _ = std::fs::write(favs_path(dir), t);
}

// ---- history: what he looked up, newest first, counted ----

pub struct HistItem {
    pub word: String,
    pub last: i64,
    pub count: i64,
}

pub fn history_path(dir: &Path) -> PathBuf {
    dir.join("history.tsv")
}

pub fn load_history(dir: &Path) -> Vec<HistItem> {
    let mut out = Vec::new();
    if let Ok(t) = std::fs::read_to_string(history_path(dir)) {
        for line in t.lines() {
            let mut p = line.split('\t');
            let word = p.next().unwrap_or("").trim();
            if word.is_empty() {
                continue;
            }
            let last = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let count = p.next().and_then(|x| x.parse().ok()).unwrap_or(1);
            out.push(HistItem { word: word.to_string(), last, count });
        }
    }
    out.sort_by(|a, b| b.last.cmp(&a.last));
    out
}

pub fn note_lookup(dir: &Path, hist: &mut Vec<HistItem>, word: &str) {
    let w = word.trim();
    if w.is_empty() || w.chars().count() > 60 {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut found = false;
    for h in hist.iter_mut() {
        if h.word.eq_ignore_ascii_case(w) {
            h.last = now;
            h.count += 1;
            found = true;
            break;
        }
    }
    if !found {
        hist.insert(0, HistItem { word: w.to_string(), last: now, count: 1 });
    }
    hist.sort_by(|a, b| b.last.cmp(&a.last));
    hist.truncate(2000);
    let mut t = String::new();
    for h in hist.iter() {
        t.push_str(&format!("{}\t{}\t{}\n", h.word.replace('\t', " "), h.last, h.count));
    }
    let _ = std::fs::write(history_path(dir), t);
}

// ---- memorisation: the shared word-state file other dictionary apps read ----

pub fn vocab_path() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(appdata).join("VidLingoDictionaries").join("shared-vocab.json"))
}

pub fn saved_state(word: &str) -> String {
    let p = match vocab_path() {
        Some(p) => p,
        None => return String::new(),
    };
    let t = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(_) => return String::new(),
    };
    let w = word.trim().to_lowercase();
    if w.is_empty() {
        return String::new();
    }
    // The file is a flat list of word objects; find the one whose word matches.
    let mut rest = t.as_str();
    while let Some(i) = rest.find("\"word\"") {
        rest = &rest[i + 6..];
        let c = match rest.find(':') {
            Some(c) => c,
            None => break,
        };
        let after = rest[c + 1..].trim_start();
        if !after.starts_with('"') {
            continue;
        }
        let body = &after[1..];
        let end = match body.find('"') {
            Some(e) => e,
            None => break,
        };
        let found = body[..end].trim().to_lowercase();
        let obj_end = body[end..].find('}').map(|x| end + x).unwrap_or(body.len());
        let obj = &body[end..obj_end];
        if found == w {
            if let Some(s) = json_get(obj, "state") {
                return s.to_string();
            }
            return String::new();
        }
        rest = &body[obj_end..];
    }
    String::new()
}

// Every word in the memorisation list, read once for the history page. The state
// the other dictionary apps use for "in memorisation" is "tolearn".
pub fn memorised() -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(p) = vocab_path() {
        paths.push(p);
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        paths.push(PathBuf::from(appdata).join("VidLingo").join("shared-vocab.json"));
    }
    for p in paths {
        let t = match std::fs::read_to_string(&p) {
            Ok(t) => t,
            Err(_) => continue,
        };
        for obj in split_objects(&t) {
            let st = json_get(&obj, "state").unwrap_or("").trim().to_string();
            if st.is_empty() {
                continue;
            }
            if let Some(w) = json_get(&obj, "word") {
                let w = w.trim().to_lowercase();
                if !w.is_empty() {
                    out.insert(w);
                }
            }
        }
    }
    out
}

// Adds the word to the memorisation list in the shared file, keeping every field
// this app does not use exactly as it was.
pub fn set_state(word: &str, state: &str) -> std::io::Result<()> {
    let p = match vocab_path() {
        Some(p) => p,
        None => return Ok(()),
    };
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let t = std::fs::read_to_string(&p).unwrap_or_else(|_| "{\n  \"format\": 1,\n  \"words\": []\n}\n".to_string());
    let w = word.trim();
    if w.is_empty() {
        return Ok(());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let lang = if crate::model::is_arabic(w) { "ar" } else { "en" };
    let key = format!("{}|{}", lang, w.to_lowercase());
    let mut objs: Vec<String> = split_objects(&t);
    let mut done = false;
    for o in objs.iter_mut() {
        if object_key(o) == key {
            *o = set_field(o, "state", state);
            *o = set_field(o, "updated", &now.to_string());
            *o = set_field(o, "source", "hoverdict");
            done = true;
            break;
        }
    }
    if !done {
        let o = format!(
            "{{\"word\":\"{}\",\"lang\":\"{}\",\"state\":\"{}\",\"saved\":false,\"added\":{},\"updated\":{},\"source\":\"hoverdict\"}}",
            json_escape(w),
            lang,
            json_escape(state),
            now,
            now
        );
        objs.push(o);
    }
    let mut out = String::from("{\n  \"format\": 1,\n  \"words\": [\n");
    for (i, o) in objs.iter().enumerate() {
        out.push_str("    ");
        out.push_str(o);
        if i + 1 < objs.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

fn split_objects(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let b: Vec<char> = t.chars().collect();
    let mut depth = 0;
    let mut cur = String::new();
    let mut in_str = false;
    let mut esc = false;
    for c in b {
        if in_str {
            cur.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                if depth >= 1 {
                    cur.push(c);
                }
            }
            '{' => {
                depth += 1;
                if depth == 2 {
                    cur.clear();
                }
                if depth >= 2 {
                    cur.push(c);
                }
            }
            '}' => {
                if depth >= 2 {
                    cur.push(c);
                }
                depth -= 1;
                if depth == 1 && !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
            }
            _ => {
                if depth >= 2 {
                    cur.push(c);
                }
            }
        }
    }
    out
}

fn object_key(o: &str) -> String {
    let w = json_get(o, "word").unwrap_or("").trim().to_lowercase();
    let l = json_get(o, "lang").unwrap_or("en").trim().to_lowercase();
    format!("{}|{}", l, w)
}

fn set_field(o: &str, key: &str, val: &str) -> String {
    let pat = format!("\"{}\"", key);
    if let Some(i) = o.find(&pat) {
        let rest = &o[i + pat.len()..];
        if let Some(c) = rest.find(':') {
            let after = &rest[c + 1..];
            let trimmed = after.trim_start();
            let lead = after.len() - trimmed.len();
            let end = if trimmed.starts_with('"') {
                trimmed[1..].find('"').map(|e| e + 2).unwrap_or(trimmed.len())
            } else {
                trimmed.find(|c: char| c == ',' || c == '}').unwrap_or(trimmed.len())
            };
            let newval = if val.parse::<i64>().is_ok() { val.to_string() } else { format!("\"{}\"", json_escape(val)) };
            let mut s = String::new();
            s.push_str(&o[..i + pat.len() + c + 1 + lead]);
            s.push_str(&newval);
            s.push_str(&trimmed[end..]);
            return s;
        }
    }
    // Insert before the closing brace.
    let mut s = o.to_string();
    if let Some(p) = s.rfind('}') {
        let newval = if val.parse::<i64>().is_ok() { val.to_string() } else { format!("\"{}\"", json_escape(val)) };
        let sep = if s[..p].trim_end().ends_with('{') { "" } else { "," };
        s.insert_str(p, &format!("{}\"{}\":{}", sep, key, newval));
    }
    s
}

pub fn map_len(m: &BTreeMap<String, i64>) -> usize {
    m.len()
}
}

#[cfg(windows)]
mod shot {
// PNG output for the UI check: the window is painted into a bitmap and written
// straight out, so the picture is the same pixels the window shows.

use std::io::Write;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc = table[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn chunk(out: &mut Vec<u8>, typ: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut with_type = Vec::with_capacity(4 + body.len());
    with_type.extend_from_slice(typ);
    with_type.extend_from_slice(body);
    out.extend_from_slice(&with_type);
    out.extend_from_slice(&crc32(&with_type).to_be_bytes());
}

// bgra: 32 bit pixels, top row first.
pub fn write_png(path: &str, w: i32, h: i32, bgra: &[u8]) -> std::io::Result<()> {
    let mut raw: Vec<u8> = Vec::with_capacity((w * h * 3 + h) as usize);
    for y in 0..h as usize {
        raw.push(0);
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            raw.push(bgra[i + 2]);
            raw.push(bgra[i + 1]);
            raw.push(bgra[i]);
        }
    }
    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    let mut f = std::fs::File::create(path)?;
    f.write_all(&out)?;
    Ok(())
}

pub struct Surface {
    pub dc: HDC,
    pub bits: *mut u8,
    pub w: i32,
    pub h: i32,
    dib: HBITMAP,
    old: HGDIOBJ,
    screen: HDC,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Surface> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(dc, dib);
            Some(Surface { dc, bits: bits as *mut u8, w, h, dib, old, screen })
        }
    }

    pub fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }

    pub fn save(&self, path: &str) -> std::io::Result<()> {
        write_png(path, self.w, self.h, self.pixels())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.dc);
            ReleaseDC(None, self.screen);
        }
    }
}

pub fn _unused(_: HWND) {}
}

#[cfg(windows)]
mod ocr;

#[cfg(windows)]
mod hover {
// The word under the mouse: a low level mouse hook to know when the pointer rests,
// and UI Automation to read the word at that point out of the window underneath.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, BSTR};

pub static PX: AtomicI64 = AtomicI64::new(-1);
pub static PY: AtomicI64 = AtomicI64::new(-1);
pub static MOVED: AtomicI64 = AtomicI64::new(0);
pub static STARTED: AtomicBool = AtomicBool::new(false);

static HOOK: Mutex<isize> = Mutex::new(0);
// What the OCR stage did last, so the window can write it into the log.
pub static OCRLOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = wparam.0 as u32;
        if m == WM_MOUSEMOVE {
            let ms = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            PX.store(ms.pt.x as i64, Ordering::Relaxed);
            PY.store(ms.pt.y as i64, Ordering::Relaxed);
            MOVED.store(now_ms(), Ordering::Relaxed);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub fn now_ms() -> i64 {
    unsafe { GetTickCount64() as i64 }
}

pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0);
        if let Ok(h) = h {
            *HOOK.lock().unwrap() = h.0 as isize;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn cursor() -> (i32, i32) {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        (p.x, p.y)
    }
}

fn clean_word(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    // UI Automation hands back the word, sometimes with the line around it.
    let mut best = String::new();
    for part in t.split(|c: char| c.is_whitespace() || c == '\u{00A0}') {
        let w: String = part
            .trim_matches(|c: char| {
                !(c.is_alphanumeric() || c == '\'' || c == '-' || c == '\u{2019}' || (0x0600..=0x06FF).contains(&(c as u32)))
            })
            .to_string();
        if w.chars().count() > best.chars().count() {
            best = w;
        }
    }
    if best.chars().count() < 2 || best.chars().count() > 40 {
        return None;
    }
    Some(best)
}

// The word at a screen point, through UI Automation's text pattern.
pub fn word_at(x: i32, y: i32) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let pt = POINT { x, y };
        let el = uia.ElementFromPoint(pt).ok()?;
        let pat: IUIAutomationTextPattern = el.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let range = pat.RangeFromPoint(pt).ok()?;
        let text: BSTR = range.GetText(-1).ok()?;
        let s = text.to_string();
        if let Some(w) = clean_word(&s) {
            return Some(w);
        }
        None
    }
}

pub fn _unused(_: HWND) {}
}

#[cfg(windows)]
mod app {
// The window, the search box, the printed page, the hover popup and the UI check.

use crate::index::Index;
use crate::model::Entry;
use crate::shot::Surface;
use crate::store::{self, HistItem, Settings};
use crate::ui::{self, Kind, Painter, Para, Run, DARK};
use dictpaths::*;
use crate::{build_index, dict_files};
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_HOVER: u32 = WM_APP + 1;
const WM_INDEXED: u32 = WM_APP + 2;
const WM_SCAN: u32 = WM_APP + 3;
// What the first-run search of the user's own folders found.
static SCAN: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);
// What the first-run index build found, handed back to the window thread.
static BUILD: std::sync::Mutex<Option<(usize, usize, f64)>> = std::sync::Mutex::new(None);
const PAD: i32 = 26;
const HEAD_H: i32 = 62;
// The shell above the search row: icon bar, tab bar, bookmark bar.
const MENU_H: i32 = 24;
const ICON_H: i32 = 42;
// The bar is hidden on a narrow window, as the .NET build does.
const ICON_MIN_W: i32 = 620;

// Every icon is drawn here on a 16 px grid with one stroke weight, so it stays crisp at
// any scale and costs nothing on disk.
fn draw_icon(p: &mut Painter, id: u16, r: RECT, c: COLORREF) {
    let ox = (r.left + r.right) / 2 - 8;
    let oy = (r.top + r.bottom) / 2 - 8;
    let w = 2;
    let seg = |p: &mut Painter, pts: &[(f32, f32)]| {
        let v: Vec<(i32, i32)> = pts
            .iter()
            .map(|&(x, y)| (ox + x.round() as i32, oy + y.round() as i32))
            .collect();
        p.stroke(&v, w, c);
    };
    match id {
        CMD_PAGE_SEARCH => {
            p.circle(ox + 7, oy + 7, 5, w, c);
            seg(p, &[(10.2, 10.2), (13.6, 13.6)]);
        }
        CMD_SAVE_WORD => {
            seg(p, &[(8.0, 2.2), (9.9, 5.9), (14.0, 6.4), (11.0, 9.3), (11.8, 13.6), (8.0, 11.4), (4.2, 13.6), (5.0, 9.3), (2.0, 6.4), (6.1, 5.9), (8.0, 2.2)]);
        }
        CMD_SPEAK => {
            seg(p, &[(2.0, 6.0), (5.0, 6.0), (8.0, 3.0), (8.0, 13.0), (5.0, 10.0), (2.0, 10.0), (2.0, 6.0)]);
            seg(p, &[(10.4, 5.8), (12.0, 8.0), (10.4, 10.2)]);
            seg(p, &[(12.4, 3.6), (14.4, 8.0), (12.4, 12.4)]);
        }
        CMD_PAGE_FAV => {
            seg(p, &[(4.0, 2.5), (12.0, 2.5), (12.0, 14.0), (8.0, 10.6), (4.0, 14.0), (4.0, 2.5)]);
        }
        CMD_PAGE_QUIZ => {
            p.circle(ox + 8, oy + 8, 6, w, c);
            seg(p, &[(5.9, 6.2), (8.0, 4.6), (10.1, 6.2), (8.7, 7.9), (8.7, 9.2)]);
            p.fill(RECT { left: ox + 8, top: oy + 11, right: ox + 9, bottom: oy + 12 }, c);
        }
        CMD_PAGE_HISTORY => {
            p.circle(ox + 8, oy + 8, 6, w, c);
            seg(p, &[(8.0, 4.6), (8.0, 8.0), (10.6, 9.4)]);
        }
        CMD_PAGE_DICTS => {
            seg(p, &[(2.5, 3.0), (6.5, 3.0), (6.5, 13.0), (2.5, 13.0), (2.5, 3.0)]);
            seg(p, &[(9.5, 3.0), (13.5, 3.0), (13.5, 13.0), (9.5, 13.0), (9.5, 3.0)]);
            seg(p, &[(2.5, 6.0), (6.5, 6.0)]);
            seg(p, &[(9.5, 6.0), (13.5, 6.0)]);
        }
        CMD_PAGE_SETTINGS => {
            p.circle(ox + 8, oy + 8, 3, w, c);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::PI / 4.0;
                seg(p, &[(8.0 + a.cos() * 4.8, 8.0 + a.sin() * 4.8), (8.0 + a.cos() * 6.6, 8.0 + a.sin() * 6.6)]);
            }
        }
        CMD_WEB => {
            p.circle(ox + 8, oy + 8, 6, w, c);
            seg(p, &[(8.0, 2.0), (8.0, 14.0)]);
            seg(p, &[(2.0, 8.0), (14.0, 8.0)]);
            seg(p, &[(3.4, 5.0), (12.6, 5.0)]);
            seg(p, &[(3.4, 11.0), (12.6, 11.0)]);
        }
        CMD_SMALLER | CMD_BIGGER => {
            seg(p, &[(2.5, 11.5), (5.5, 4.5), (8.5, 11.5)]);
            seg(p, &[(3.7, 8.6), (7.3, 8.6)]);
            seg(p, &[(10.5, 8.0), (14.5, 8.0)]);
            if id == CMD_BIGGER {
                seg(p, &[(12.5, 6.0), (12.5, 10.0)]);
            }
        }
        _ => {}
    }
}
const TABS_H: i32 = 30;
const BOOK_H: i32 = 26;
const SEARCH_H: i32 = 64;

// The menu bar, drawn in the window like the .NET menu strip. An id of 0 is a separator,
// and the third field says whether the item is live in this build yet.
pub const MENUS: [(&str, &[(u16, &str, bool)]); 5] = [
    ("File", &[
        (CMD_NEW_TAB, "New tab", true),
        (CMD_CLOSE_TAB, "Close tab", true),
        (0, "", false),
        (CMD_EXPORT_SAVED, "Export saved words to CSV...", false),
        (CMD_IMPORT_LIST, "Import a word list...", false),
        (0, "", false),
        (CMD_EXIT, "Exit", true),
    ]),
    ("Edit", &[
        (CMD_COPY_WORD, "Copy the word", false),
        (CMD_COPY_DEF, "Copy the definition", false),
        (CMD_CLEAR_BOX, "Clear the search box", true),
        (CMD_CLEAR_HISTORY, "Clear the lookup history", true),
    ]),
    ("View", &[
        (CMD_VIEW_FULL, "Full mode", true),
        (CMD_VIEW_COMPACT, "Compact mode", false),
        (0, "", false),
        (CMD_THEME_DARK, "Theme: Dark", false),
        (CMD_THEME_LIGHT, "Theme: Light", false),
        (CMD_THEME_VERBACE, "Theme: Verbace-like", false),
        (0, "", false),
        (CMD_BIGGER, "Bigger text", false),
        (CMD_SMALLER, "Smaller text", false),
    ]),
    ("Tools", &[
        (CMD_DIAG, "Diagnostics...", true),
        (CMD_PAUSE_HOVER, "Pause hover for 30 minutes", false),
        (CMD_OPEN_DICT_DIR, "Open the dictionaries folder", true),
        (CMD_RELOAD_DICTS, "Reload dictionaries", true),
        (CMD_PACKS, "Dictionary packs...", false),
    ]),
    ("Help", &[
        (CMD_ABOUT, "About HoverDict", true),
        (CMD_SHORTCUTS, "Keyboard shortcuts", false),
    ]),
];

// Commands the menu and the icon bar send.
const CMD_NEW_TAB: u16 = 1001;
const CMD_CLOSE_TAB: u16 = 1002;
const CMD_EXPORT_SAVED: u16 = 1003;
const CMD_IMPORT_LIST: u16 = 1004;
const CMD_EXIT: u16 = 1005;
const CMD_COPY_WORD: u16 = 1011;
const CMD_COPY_DEF: u16 = 1012;
const CMD_CLEAR_BOX: u16 = 1013;
const CMD_CLEAR_HISTORY: u16 = 1014;
const CMD_VIEW_FULL: u16 = 1021;
const CMD_VIEW_COMPACT: u16 = 1022;
const CMD_THEME_DARK: u16 = 1023;
const CMD_THEME_LIGHT: u16 = 1024;
const CMD_THEME_VERBACE: u16 = 1025;
const CMD_BIGGER: u16 = 1026;
const CMD_SMALLER: u16 = 1027;
const CMD_DIAG: u16 = 1031;
const CMD_PAUSE_HOVER: u16 = 1032;
const CMD_OPEN_DICT_DIR: u16 = 1033;
const CMD_RELOAD_DICTS: u16 = 1034;
const CMD_PACKS: u16 = 1035;
const CMD_ABOUT: u16 = 1041;
const CMD_SHORTCUTS: u16 = 1042;
const CMD_PAGE_SEARCH: u16 = 1051;
const CMD_PAGE_FAV: u16 = 1052;
const CMD_PAGE_QUIZ: u16 = 1053;
const CMD_PAGE_HISTORY: u16 = 1054;
const CMD_PAGE_DICTS: u16 = 1055;
const CMD_PAGE_SETTINGS: u16 = 1056;
const CMD_ADD_FOLDER: u16 = 1061;
const CMD_ADD_FILES: u16 = 1062;
const CMD_SAVE_WORD: u16 = 1063;
const CMD_SPEAK: u16 = 1064;
const CMD_WEB: u16 = 1065;
const CMD_MENU_ALL: u16 = 1066;
const CMD_REMOVE_DICT: u16 = 1067;
const CMD_PIN_FOLDER: u16 = 1068;
const CMD_PIN_RECENT: u16 = 1069;
const CMD_FAV_OPEN: u16 = 1071;
const CMD_FAV_LOOKUP: u16 = 1072;
const CMD_FAV_DELETE: u16 = 1073;
const CMD_FAV_EXPORT: u16 = 1074;
const CMD_FAV_FILTER: u16 = 1075;
const CMD_QUIZ_NEXT: u16 = 1076;
const CMD_QUIZ_ANSWER: u16 = 1080;
const EN_CHANGE: u32 = 0x0300;

#[derive(PartialEq, Clone, Copy)]
pub enum View {
    Search,
    History,
    Dictionaries,
    Settings,
    Favourites,
    Quiz,
}

#[derive(Clone)]
pub struct Tab {
    pub title: String,
    pub query: String,
    pub view: View,
    pub scroll: i32,
}

pub struct App {
    pub dir: PathBuf,
    pub settings: Settings,
    pub idx: Option<Index>,
    pub query: String,
    pub hits: Vec<(String, Entry)>,
    pub entry: Option<Entry>,
    pub page: Vec<Para>,
    pub page_h: i32,
    pub scroll: i32,
    pub chips: Vec<(String, RECT)>,
    pub hist_chip: RECT,
    pub add_dir_chip: RECT,
    pub add_file_chip: RECT,
    pub scanning: bool,
    pub icon_rects: Vec<(u16, RECT)>,
    // The bar's height this paint: zero when the window is too narrow for it.
    pub icons_h: i32,
    // Icon names, shown as a tip after a short dwell.
    pub icon_tips: Vec<(u16, RECT, &'static str)>,
    pub hover_icon: Option<u16>,
    pub hover_since: i64,
    pub tip: Option<(&'static str, RECT)>,
    pub tab_rects: Vec<(usize, RECT)>,
    pub newtab_rect: RECT,
    pub closetab_rect: RECT,
    pub book_rects: Vec<(String, RECT)>,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub pins: Vec<String>,
    pub menu_open: Option<usize>,
    pub menu_rects: Vec<RECT>,
    pub drop_rects: Vec<(u16, RECT)>,
    pub hist_rows: Vec<(String, RECT, RECT)>,
    pub hist_mem: std::collections::HashSet<String>,
    pub hist_off: usize,
    pub hist: Vec<HistItem>,
    pub view: View,
    pub dict_rows: Vec<(String, String, String, String)>,
    pub dict_sel: Option<usize>,
    pub favs: Vec<Fav>,
    pub fav_sel: Option<usize>,
    pub fav_filter: u8,
    pub quiz: Quiz,
    pub page_btn: Vec<(u16, RECT)>,
    pub page_row: Vec<(usize, RECT)>,
    pub fav_rows: Vec<usize>,
    pub pin_btn: Vec<(u16, RECT)>,
    pub closetab_rects: Vec<(usize, RECT)>,
    pub search_box: RECT,
    pub shell: i32,
    pub rng: u64,
    pub status: String,
    pub building: bool,
    pub count_line: String,
    pub hwnd: HWND,
    pub edit: HWND,
    pub popup: HWND,
    pub popup_word: String,
    pub popup_page: Vec<Para>,
    pub popup_h: i32,
    pub popup_w: i32,
    pub popup_rect: RECT,
    pub show_popup: bool,
    pub offscreen: bool,
    pub t_open: f64,
    pub t_build: f64,
    pub t_search: f64,
    pub t_paint: f64,
    pub t_popup: f64,
    pub t_ready: f64,
    pub log: Vec<String>,
    pub hover_on: bool,
    pub last_hover: String,
    // A word this build paints on the real screen, so the reader has something true to read.
    pub probe: Option<(i32, i32, String)>,
    pub dwell_start: i64,
    pub dwell_pt: (i32, i32),
    pub hover_busy: bool,
    pub popup_shown_at: i64,
    pub start_tick: i64,
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

// "3 h ago" rather than a clock time: no timezone guess, and it reads at a glance.
fn age_text(ms: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let s = ((now - ms).max(0)) / 1000;
    if s < 90 {
        "just now".to_string()
    } else if s < 3600 {
        format!("{} min ago", s / 60)
    } else if s < 86400 {
        format!("{} h ago", s / 3600)
    } else {
        format!("{} d ago", s / 86400)
    }
}

fn filetime_ms(ft: FILETIME) -> i64 {
    ((ft.dwHighDateTime as i64) << 32 | ft.dwLowDateTime as i64) / 10_000
}

// Milliseconds since this process was created: the real launch to first keystroke.
fn since_launch_ms() -> f64 {
    unsafe {
        let mut c = FILETIME::default();
        let mut e = FILETIME::default();
        let mut k = FILETIME::default();
        let mut u = FILETIME::default();
        if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).is_err() {
            return 0.0;
        }
        let now = GetSystemTimePreciseAsFileTime();
        (filetime_ms(now) - filetime_ms(c)) as f64
    }
}

// A painter on a screen DC, for measuring before anything is painted.
fn measure<T>(f: impl FnOnce(&mut Painter) -> T) -> T {
    unsafe {
        let dc = GetDC(None);
        let mut p = Painter::new(dc);
        let r = f(&mut p);
        ReleaseDC(None, dc);
        r
    }
}

impl App {
    fn new(dir: PathBuf) -> App {
        let settings = store::load_settings(&dir);
        let pins = settings.pins.clone();
        App {
            dir: dir.clone(),
            settings,
            idx: None,
            query: String::new(),
            hits: Vec::new(),
            entry: None,
            page: Vec::new(),
            page_h: 0,
            scroll: 0,
            chips: Vec::new(),
            add_dir_chip: RECT::default(),
            add_file_chip: RECT::default(),
            scanning: false,
            icon_rects: Vec::new(),
            icons_h: ICON_H,
            icon_tips: Vec::new(),
            hover_icon: None,
            hover_since: 0,
            tip: None,
            tab_rects: Vec::new(),
            newtab_rect: RECT::default(),
            closetab_rect: RECT::default(),
            book_rects: Vec::new(),
            tabs: vec![Tab { title: "Search".into(), query: String::new(), view: View::Search, scroll: 0 }],
            tab: 0,
            pins,
            menu_open: None,
            menu_rects: Vec::new(),
            drop_rects: Vec::new(),
            hist_chip: RECT::default(),
            hist_rows: Vec::new(),
            hist_mem: std::collections::HashSet::new(),
            hist_off: 0,
            hist: store::load_history(&dir),
            view: View::Search,
            dict_rows: Vec::new(),
            dict_sel: None,
            favs: store::load_favs(&dir),
            fav_sel: None,
            fav_filter: 0,
            quiz: Quiz::default(),
            page_btn: Vec::new(),
            page_row: Vec::new(),
            fav_rows: Vec::new(),
            pin_btn: Vec::new(),
            closetab_rects: Vec::new(),
            search_box: RECT::default(),
            shell: 0,
            rng: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as u64 | 1).unwrap_or(88172645463325252),
            status: String::new(),
            building: false,
            count_line: String::new(),
            hwnd: HWND::default(),
            edit: HWND::default(),
            popup: HWND::default(),
            popup_word: String::new(),
            popup_page: Vec::new(),
            popup_h: 0,
            popup_w: 420,
            popup_rect: RECT::default(),
            show_popup: false,
            offscreen: false,
            t_open: 0.0,
            t_build: 0.0,
            t_search: 0.0,
            t_paint: 0.0,
            t_popup: 0.0,
            t_ready: 0.0,
            log: Vec::new(),
            hover_on: true,
            last_hover: String::new(),
            probe: None,
            dwell_start: 0,
            dwell_pt: (0, 0),
            hover_busy: false,
            popup_shown_at: 0,
            start_tick: crate::hover::now_ms(),
        }
    }

    fn note(&mut self, s: &str) {
        self.log.push(s.to_string());
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.hdi")
    }

    fn dict_dirs(&self) -> Vec<PathBuf> {
        let mut v = vec![self.dir.clone()];
        let d = self.dir.join("dicts");
        if d.exists() {
            v.push(d);
        }
        // Exactly the folders the .NET app looks in on this machine, so his
        // dictionaries are found where they already are.
        if let Some(appdata) = appdata_dir() {
            let hd = appdata.join("HoverDict");
            for sub in ["dicts", "packs"] {
                let p = hd.join(sub);
                if p.exists() {
                    v.push(p);
                }
            }
            let vl = appdata.join("VidLingoDictionaries");
            for sub in ["dicts", "packs"] {
                let p = vl.join(sub);
                if p.exists() {
                    v.push(p);
                }
            }
            if let Ok(t) = std::fs::read_to_string(hd.join("settings.json")) {
                for f in json_strings_after(&t, "DictFolders") {
                    if !f.trim().is_empty() {
                        v.push(PathBuf::from(f.trim()));
                    }
                }
            }
        }
        for p in read_extra() {
            if p.is_dir() {
                v.push(p);
            }
        }
        if let Ok(extra) = std::env::var("HOVERDICT_MDX_DIRS") {
            for p in extra.split(';') {
                if !p.trim().is_empty() {
                    v.push(PathBuf::from(p.trim()));
                }
            }
        }
        v
    }

    // Every file the index is built from: the folders above, the loose dictionary files
    // the .NET app reads straight out of the Downloads folder, and anything he added by hand.
    fn all_files(&self) -> Vec<PathBuf> {
        let mut files = dict_files(&self.dict_dirs());
        if let Some(profile) = profile_dir() {
            let dl = profile.join("Downloads");
            if let Ok(rd) = std::fs::read_dir(&dl) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_file() && is_dict_ext(&p) {
                        files.push(p);
                    }
                }
            }
        }
        for p in read_extra() {
            if p.is_file() {
                files.push(p);
            }
        }
        files.sort();
        files.dedup();
        files
    }

    // Build again from every file found now, off the message loop, and redraw when it lands.
    fn reindex(&mut self) {
        let files = self.all_files();
        if files.is_empty() {
            self.status = "no dictionaries found yet - use Add files or Add folder".into();
            self.start_scan();
            return;
        }
        self.building = true;
        self.status = format!("reading {} dictionary files...", files.len());
        let out = self.index_path();
        let h = self.hwnd.0 as usize;
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let r = build_index(&files, &out);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if let Ok(mut g) = BUILD.lock() {
                *g = Some((r.entries, r.files, ms));
            }
            unsafe {
                let _ = PostMessageW(HWND(h as *mut _), WM_INDEXED, WPARAM(0), LPARAM(0));
            }
        });
    }

    // Nothing found where the app expects it: walk his profile in the background and say
    // what turned up in the status line. The window is never held up by it.
    fn start_scan(&mut self) {
        if self.scanning || self.hwnd.is_invalid() {
            return;
        }
        self.scanning = true;
        self.status = "looking for dictionaries in your folders...".into();
        let h = self.hwnd.0 as usize;
        std::thread::spawn(move || {
            let found = scan_profile();
            if let Ok(mut g) = SCAN.lock() {
                *g = Some(found);
            }
            unsafe {
                let _ = PostMessageW(HWND(h as *mut _), WM_SCAN, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn open_index(&mut self) -> bool {
        let t0 = std::time::Instant::now();
        self.idx = Index::open(&self.index_path());
        self.t_open = t0.elapsed().as_secs_f64() * 1000.0;
        self.idx.is_some()
    }

    fn rebuild_index(&mut self) {
        let files = self.all_files();
        if files.is_empty() {
            self.status = "no dictionaries found yet - use Add files or Add folder".into();
            self.start_scan();
            return;
        }
        self.status = format!("building the index from {} files...", files.len());
        let out = self.index_path();
        let t0 = std::time::Instant::now();
        let r = build_index(&files, &out);
        self.t_build = t0.elapsed().as_secs_f64() * 1000.0;
        self.note(&format!(
            "index built: files {} entries {} bytes {} in {:.0} ms",
            r.files, r.entries, r.bytes, self.t_build
        ));
        for e in r.errors.iter() {
            self.note(&format!("dict error: {}", e));
        }
        self.status.clear();
        self.open_index();
    }

    // ---- search ----

    fn run_search(&mut self, width: i32) {
        let t0 = std::time::Instant::now();
        self.hits.clear();
        let q = self.query.trim().to_string();
        self.set_tab_title(&q);
        self.entry = None;
        self.scroll = 0;
        if q.is_empty() {
            self.welcome_page(width);
            self.t_search = 0.0;
            return;
        }
        if let Some(idx) = self.idx.as_ref() {
            let list = idx.prefix(&q, 10);
            self.entry = idx.exact(&q);
            if self.entry.is_none() {
                if let Some(first) = list.first() {
                    self.entry = Some(first.1.clone());
                }
            }
            let qk = crate::model::norm(&q);
            self.hits = list.into_iter().filter(|(h, _)| crate::model::norm(h) != qk).collect();
        }
        let n = self.hits.len() + if self.entry.is_some() { 1 } else { 0 };
        self.count_line = match n {
            0 => "no match".to_string(),
            1 => "1 match".to_string(),
            _ => format!("{} matches", n),
        };
        self.build_page(width);
        if let Some(e) = self.entry.clone() {
            store::note_lookup(&self.dir, &mut self.hist, &e.head);
        }
        self.t_search = t0.elapsed().as_secs_f64() * 1000.0;
    }

    // The page before anything is typed: what is loaded and how fast it opened.
    fn welcome_page(&mut self, width: i32) {
        self.set_tab_title("");
        let col = (width - PAD * 2).max(160);
        let t = &DARK;
        let n = self.idx.as_ref().map(|i| i.n).unwrap_or(0);
        let mut page: Vec<Para> = Vec::new();
        let (head, sub) = if self.building {
            ("Reading the dictionaries".to_string(), "the first run builds the index once".to_string())
        } else if n == 0 {
            ("No dictionary yet".to_string(), "put the .mdx files next to the program, or in a dicts subfolder".to_string())
        } else {
            (
                format!("{} entries", n),
                format!("index opened in {:.2} ms, read straight from disk", self.t_open),
            )
        };
        page.push(Para {
            runs: vec![Run { s: head, pt: 17.0, weight: 700, italic: false, color: t.head }],
            indent: 0,
            gap: 6,
            rtl: false,
            kind: Kind::Para,
        });
        page.push(Para {
            runs: vec![Run { s: sub, pt: 10.5, weight: 400, italic: false, color: t.dim }],
            indent: 0,
            gap: 3,
            rtl: false,
            kind: Kind::Para,
        });
        page.push(Para {
            runs: vec![Run {
                s: "Type to search. Rest the mouse on a word in any window to look it up here.".into(),
                pt: 11.5,
                weight: 400,
                italic: false,
                color: t.text,
            }],
            indent: 0,
            gap: 22,
            rtl: false,
            kind: Kind::Para,
        });
        self.page = page;
        self.page_h = measure(|p| self.measure_blocks(p, col));
        self.chips = measure(|p| self.chip_rects(p, width));
        self.count_line.clear();
    }

    // ---- history page ----

    fn open_history(&mut self, width: i32) {
        self.view = View::History;
        self.hist = store::load_history(&self.dir);
        self.hist_mem = store::memorised();
        self.hist_off = 0;
        self.count_line = format!("{} words", self.hist.len());
        self.layout_history(width);
    }

    fn layout_history(&mut self, width: i32) {
        let mut rows: Vec<(String, RECT, RECT)> = Vec::new();
        let mut y = self.page_top() + 52;
        let right = width - PAD;
        for h in self.hist.iter().skip(self.hist_off).take(80) {
            let r = RECT { left: PAD, top: y, right, bottom: y + 26 };
            let s = RECT { left: right - 30, top: y + 2, right: right - 4, bottom: y + 24 };
            rows.push((h.word.clone(), r, s));
            y += 26;
        }
        self.hist_rows = rows;
    }

    fn paint_history(&mut self, p: &mut Painter, w: i32, h: i32) {
        let t = &DARK;
        let right = w - PAD;
        let top = self.page_top() + 24;
        p.text_at("WORD", PAD, top, 9.5, 700, false, t.dim, false);
        p.text_at("LAST LOOKED UP", PAD + 300, top, 9.5, 700, false, t.dim, false);
        p.text_at("TIMES", PAD + 440, top, 9.5, 700, false, t.dim, false);
        p.text_at("MEMORISED", right - 92, top, 9.5, 700, false, t.dim, false);
        p.hline(PAD, right, top + 16, t.sep);
        if self.hist.is_empty() {
            p.text_at("nothing looked up yet", PAD, top + 34, 11.0, 400, true, t.dim, false);
            return;
        }
        let rows = self.hist_rows.clone();
        for (i, (word, r, s)) in rows.iter().enumerate() {
            let idx = self.hist_off + i;
            if idx >= self.hist.len() || r.bottom > h {
                break;
            }
            let item = &self.hist[idx];
            let rtl = crate::model::mostly_arabic(word);
            p.text_at(word, PAD, r.top + 4, 11.5, 400, false, t.text, rtl);
            p.text_at(&age_text(item.last), PAD + 300, r.top + 6, 10.0, 400, false, t.dim, false);
            p.text_at(&item.count.to_string(), PAD + 440, r.top + 6, 10.0, 400, false, t.dim, false);
            let on = self.hist_mem.contains(&word.to_lowercase());
            let star = if on { "\u{2605}" } else { "\u{2606}" };
            p.text_at(star, s.left + 4, r.top + 2, 13.0, 400, false, if on { t.pos } else { t.dim }, false);
        }
    }

    // One zoom value for the whole program, saved the moment it changes.
    fn set_zoom(&mut self, z: f32, hwnd: HWND) {
        let z = z.clamp(0.7, 2.4);
        if (z - self.settings.zoom).abs() < 0.001 {
            return;
        }
        self.settings.zoom = z;
        self.save_now();
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        if self.entry.is_some() {
            self.build_page(rc.right);
        }
        self.status = format!("text {}%", (z * 100.0).round() as i32);
        unsafe {
            InvalidateRect(hwnd, None, false);
        }
    }

    fn build_page(&mut self, width: i32) {
        let col = (width - PAD * 2).max(160);
        self.page = match self.entry.as_ref() {
            Some(e) => ui::page(e, usize::MAX, &DARK),
            None => Vec::new(),
        };
        // Zoom is the reader's own setting: it scales the entry text, never the chrome.
        let z = self.settings.zoom;
        if (z - 1.0).abs() > 0.001 {
            for item in self.page.iter_mut() {
                for r in item.runs.iter_mut() {
                    r.pt *= z;
                }
            }
        }
        self.page_h = measure(|p| self.measure_blocks(p, col));
        self.chips = measure(|p| self.chip_rects(p, width));
    }

    fn measure_blocks(&mut self, p: &mut Painter, col: i32) -> i32 {
        let mut y = 8;
        for item in self.page.iter() {
            y += item.gap;
            if item.kind == Kind::Rule {
                y += 12;
                continue;
            }
            if item.kind == Kind::Row {
                let mut h = 0;
                for r in item.runs.iter() {
                    let (_, hh) = p.measure_text(&r.s, r.pt, r.weight, r.italic);
                    if hh > h {
                        h = hh;
                    }
                }
                y += h.max(p.px(20.0 * self.settings.zoom));
                continue;
            }
            if item.kind == Kind::Pair {
                y += p.measure_pair(&item.runs, col - item.indent, 16);
                continue;
            }
            let mut h = 0;
            for r in item.runs.iter() {
                let hh = p.measure_para(r, col - item.indent, item.rtl);
                if hh > h {
                    h = hh;
                }
            }
            y += h;
        }
        y + 10
    }

    // ---- the shell: icon bar, tab bar, bookmark bar ----

    fn paint_shell(&mut self, p: &mut Painter, w: i32) {
        let t = &DARK;
        let narrow = w < 380;
        // menu bar
        p.fill(RECT { left: 0, top: 0, right: w, bottom: MENU_H }, t.card);
        self.menu_rects.clear();
        let mut mx = 8;
        for (i, (name, _)) in MENUS.iter().enumerate() {
            let (tw, th) = p.measure_text(name, 10.5, 400, false);
            let r = RECT { left: mx, top: 0, right: mx + tw + 18, bottom: MENU_H };
            if self.menu_open == Some(i) {
                p.fill(r, t.accent);
            }
            let fg = if self.menu_open == Some(i) { t.ui } else { t.text };
            p.text_at(name, r.left + 9, (MENU_H - th) / 2, 10.5, 400, false, fg, false);
            self.menu_rects.push(r);
            mx += tw + 18;
        }
        p.hline(0, w, MENU_H - 1, t.sep);

        // icon bar: flat buttons, drawn icons, the name only as a tooltip
        let iy = MENU_H;
        self.icon_rects.clear();
        self.icon_tips.clear();
        if self.icons_h > 0 {
            p.fill(RECT { left: 0, top: iy, right: w, bottom: iy + ICON_H }, t.bg);
            p.hline(0, w, iy + ICON_H - 1, t.sep);
            let saved = self
                .entry
                .as_ref()
                .map(|e| self.favs.iter().any(|f| f.word == e.head))
                .unwrap_or(false);
            let items: [(u16, &str, bool, i32); 11] = [
                (CMD_PAGE_SEARCH, "Dictionary", true, 42),
                (CMD_SAVE_WORD, if saved { "Saved" } else { "Save word" }, self.entry.is_some(), 42),
                (CMD_SPEAK, "Say the word", self.entry.is_some(), 42),
                (CMD_PAGE_FAV, "Favourites", true, 42),
                (CMD_PAGE_QUIZ, "Quiz", true, 42),
                (CMD_PAGE_HISTORY, "History", true, 42),
                (CMD_PAGE_DICTS, "Dictionaries and watched folders", true, 42),
                (CMD_PAGE_SETTINGS, "Settings", true, 42),
                (CMD_WEB, "Web lookup", true, 42),
                (CMD_SMALLER, "Smaller text", true, 44),
                (CMD_BIGGER, "Bigger text", true, 44),
            ];
            let mut x = 8;
            for (i, (id, tip, on, bw)) in items.iter().enumerate() {
                if i == 3 || i == 8 {
                    p.vline(x + 7, iy + 8, iy + ICON_H - 8, t.sep);
                    x += 15;
                }
                let r = RECT { left: x, top: iy + 6, right: x + bw, bottom: iy + 36 };
                let fg = if *on { t.text } else { t.dim };
                draw_icon(p, *id, r, fg);
                self.icon_rects.push((*id, r));
                self.icon_tips.push((*id, r, *tip));
                x += bw;
            }
            if !narrow {
                let hr = RECT { left: w - PAD - 30, top: iy + 6, right: w - PAD, bottom: iy + 36 };
                let (hw, hh) = p.measure_text("\u{2630}", 11.0, 400, false);
                p.text_at("\u{2630}", hr.left + (30 - hw) / 2, hr.top + ((hr.bottom - hr.top) - hh) / 2, 11.0, 400, false, t.text, false);
                self.icon_rects.push((CMD_MENU_ALL, hr));
            }
        }

        // search row, under the icon bar
        let sy = iy + self.icons_h;
        p.fill(RECT { left: 0, top: sy, right: w, bottom: sy + SEARCH_H }, t.bg);
        p.hline(0, w, sy + SEARCH_H - 1, t.sep);
        let field_w = (w - PAD * 2 - 44 - 92 - 104).max(120);
        let field = RECT { left: PAD, top: sy + 14, right: PAD + field_w, bottom: sy + 50 };
        p.fill(field, t.field);
        self.search_box = field;
        if self.offscreen || self.query.is_empty() {
            let (_, fh) = p.measure_text("Ag", 12.0, 400, false);
            let ty2 = field.top + (36 - fh) / 2;
            if self.query.is_empty() {
                p.text_at("search a word", field.left + 12, ty2, 12.0, 400, false, t.dim, false);
            } else {
                let q = self.query.clone();
                let rtl = crate::model::mostly_arabic(&q);
                p.text_at(&q, field.left + 12, ty2, 12.0, 400, false, t.text, rtl);
            }
        }
        if !narrow {
            let (_, ch) = p.measure_text("Ag", 9.5, 400, false);
            let c = self.count_line.clone();
            p.text_at(&c, field.right + 10, field.top + (36 - ch) / 2, 9.5, 400, false, t.dim, false);
        }
        let bx = w - PAD - 92;
        let clear = RECT { left: bx - 44, top: sy + 14, right: bx - 6, bottom: sy + 50 };
        p.fill(clear, t.card);
        let (xw, xh) = p.measure_text("\u{2715}", 11.0, 400, false);
        p.text_at("\u{2715}", clear.left + (38 - xw) / 2, clear.top + (36 - xh) / 2, 11.0, 400, false, t.dim, false);
        let sb = RECT { left: bx, top: sy + 14, right: w - PAD, bottom: sy + 50 };
        p.fill(sb, t.accent);
        let (sw, sh2) = p.measure_text("Search", 10.5, 700, false);
        p.text_at("Search", sb.left + (sb.right - sb.left - sw) / 2, sb.top + (36 - sh2) / 2, 10.5, 700, false, t.ui, false);

        // tab bar: only when a second tab exists, and not in a very narrow window
        let mut ty = sy + SEARCH_H;
        self.tab_rects.clear();
        self.closetab_rects.clear();
        self.newtab_rect = RECT::default();
        if self.tabs.len() > 1 && !narrow {
            p.fill(RECT { left: 0, top: ty, right: w, bottom: ty + TABS_H }, t.bg);
            let mut tx = PAD;
            for (i, tab) in self.tabs.clone().iter().enumerate() {
                let (tw, th) = p.measure_text(&tab.title, 10.5, 400, false);
                let bw = (tw + 34).min(200).max(96);
                let r = RECT { left: tx, top: ty + 3, right: tx + bw, bottom: ty + TABS_H };
                p.fill(r, if i == self.tab { t.card } else { t.bg });
                let fg = if i == self.tab { t.text } else { t.dim };
                p.text_at(&tab.title, r.left + 10, r.top + ((r.bottom - r.top) - th) / 2 - 1, 10.5, 400, false, fg, false);
                let (cw, chh) = p.measure_text("\u{2715}", 9.0, 400, false);
                let cr = RECT { left: r.right - 20, top: r.top + 4, right: r.right - 4, bottom: r.bottom - 4 };
                p.text_at("\u{2715}", cr.left + ((cr.right - cr.left) - cw) / 2, cr.top + ((cr.bottom - cr.top) - chh) / 2, 9.0, 400, false, t.dim, false);
                self.closetab_rects.push((i, cr));
                self.tab_rects.push((i, r));
                tx += bw + 3;
            }
            let nr = RECT { left: tx + 2, top: ty + 3, right: tx + 28, bottom: ty + TABS_H };
            p.fill(nr, t.bg);
            let (pw, ph) = p.measure_text("+", 12.0, 400, false);
            p.text_at("+", nr.left + (26 - pw) / 2, nr.top + ((nr.bottom - nr.top) - ph) / 2, 12.0, 400, false, t.dim, false);
            self.newtab_rect = nr;
            p.hline(0, w, ty + TABS_H - 1, t.sep);
            ty += TABS_H;
        }

        // the pinned bar: always the same height, the label and two buttons
        let by = ty;
        p.fill(RECT { left: 0, top: by, right: w, bottom: by + BOOK_H }, t.bg);
        let (lw, lh) = p.measure_text("Pinned:", 9.5, 700, false);
        p.text_at("Pinned:", PAD, by + (BOOK_H - lh) / 2, 9.5, 700, false, t.dim, false);
        self.book_rects.clear();
        let mut bxx = PAD + lw + 10;
        for label in self.pins.clone() {
            let short = cut(&label, 17);
            let (tw, th) = p.measure_text(&short, 9.5, 400, false);
            let bw = tw + 18;
            let r = RECT { left: bxx, top: by + 3, right: bxx + bw, bottom: by + BOOK_H - 3 };
            p.fill(r, t.card);
            p.text_at(&short, r.left + 9, r.top + ((r.bottom - r.top) - th) / 2, 9.5, 400, false, t.text, false);
            self.book_rects.push((label, r));
            bxx += bw + 4;
        }
        self.pin_btn.clear();
        for (id, label) in [(CMD_PIN_FOLDER, "+ pin a folder"), (CMD_PIN_RECENT, "recent \u{25be}")] {
            let (tw, th) = p.measure_text(label, 9.5, 400, false);
            let bw = tw + 18;
            let r = RECT { left: bxx, top: by + 3, right: bxx + bw, bottom: by + BOOK_H - 3 };
            p.fill(r, t.card);
            p.text_at(label, r.left + 9, r.top + ((r.bottom - r.top) - th) / 2, 9.5, 400, false, t.text, false);
            self.pin_btn.push((id, r));
            bxx += bw + 4;
        }
        p.hline(0, w, by + BOOK_H - 1, t.sep);
        self.shell = by + BOOK_H;

        // the open menu, over everything below it
        self.drop_rects.clear();
        if let Some(i) = self.menu_open {
            let items = MENUS[i].1;
            let mut dw = 0;
            for (_, label, _) in items.iter() {
                let (tw, _) = p.measure_text(label, 10.0, 400, false);
                dw = dw.max(tw);
            }
            dw += 40;
            let mut dy = MENU_H;
            let mut dh = 8;
            for (_, label, _) in items.iter() {
                dh += if label.is_empty() { 7 } else { 24 };
            }
            let dx = self.menu_rects.get(i).map(|r| r.left).unwrap_or(8);
            p.fill(RECT { left: dx, top: dy, right: dx + dw, bottom: dy + dh }, t.card);
            let mut iy2 = dy + 4;
            for (id, label, on) in items.iter() {
                if label.is_empty() {
                    p.hline(dx + 8, dx + dw - 8, iy2 + 3, t.sep);
                    iy2 += 7;
                    continue;
                }
                let r = RECT { left: dx, top: iy2, right: dx + dw, bottom: iy2 + 24 };
                let fg = if *on { t.text } else { t.dim };
                let (_, th) = p.measure_text(label, 10.0, 400, false);
                p.text_at(label, dx + 14, iy2 + (24 - th) / 2, 10.0, 400, false, fg, false);
                self.drop_rects.push((*id, r));
                iy2 += 24;
            }
        }
    }

    fn set_tab_title(&mut self, word: &str) {
        let title = tab_title(word);
        if let Some(t) = self.tabs.get_mut(self.tab) {
            t.title = title;
        }
    }

    fn close_tab_at(&mut self, i: usize, w: i32) {
        if self.tabs.len() <= 1 || i >= self.tabs.len() {
            return;
        }
        self.tab = i;
        self.close_tab(w);
    }

    fn switch_tab(&mut self, i: usize, w: i32) {
        if i == self.tab || i >= self.tabs.len() {
            return;
        }
        if let Some(cur) = self.tabs.get_mut(self.tab) {
            cur.query = self.query.clone();
            cur.view = self.view;
            cur.scroll = self.scroll;
        }
        self.tab = i;
        let t = self.tabs[i].clone();
        self.query = t.query.clone();
        self.view = t.view;
        self.scroll = t.scroll;
        unsafe {
            let q = crate::ui::wide(&self.query);
            SetWindowTextW(self.edit, PCWSTR(q.as_ptr()));
        }
        if self.view == View::History {
            self.open_history(w);
        } else if self.query.is_empty() {
            self.welcome_page(w);
        } else {
            self.run_search(w);
        }
    }

    fn new_tab(&mut self, w: i32) {
        if let Some(cur) = self.tabs.get_mut(self.tab) {
            cur.query = self.query.clone();
            cur.view = self.view;
            cur.scroll = self.scroll;
        }
        self.tabs.push(Tab { title: "Search".into(), query: String::new(), view: View::Search, scroll: 0 });
        let i = self.tabs.len() - 1;
        self.tab = i;
        self.query.clear();
        self.view = View::Search;
        self.scroll = 0;
        unsafe {
            SetWindowTextW(self.edit, w!(""));
        }
        self.welcome_page(w);
    }

    fn close_tab(&mut self, w: i32) {
        if self.tabs.len() <= 1 {
            return;
        }
        self.tabs.remove(self.tab);
        if self.tab >= self.tabs.len() {
            self.tab = self.tabs.len() - 1;
        }
        let t = self.tabs[self.tab].clone();
        self.query = t.query;
        self.view = t.view;
        self.scroll = t.scroll;
        unsafe {
            let q = crate::ui::wide(&self.query);
            SetWindowTextW(self.edit, PCWSTR(q.as_ptr()));
        }
        if self.query.is_empty() {
            self.welcome_page(w);
        } else {
            self.run_search(w);
        }
    }

    fn chip_rects(&mut self, p: &mut Painter, width: i32) -> Vec<(String, RECT)> {
        let mut out = Vec::new();
        let mut x = PAD;
        let right = width - PAD - 104;
        for (head, _) in self.hits.iter() {
            let (tw, th) = p.measure_text(head, 10.5, 400, false);
            let cw = tw + 22;
            if x + cw > right && x > PAD {
                break;
            }
            out.push((head.clone(), RECT { left: x, top: self.shell + 3, right: x + cw, bottom: self.shell + 25 }));
            x += cw + 6;
        }
        out
    }

    fn chips_h(&self) -> i32 {
        if self.chips.is_empty() {
            0
        } else {
            34
        }
    }

    fn page_top(&self) -> i32 {
        self.shell + if self.view == View::Search { 34 } else { 0 } + 10
    }

    // ---- painting ----

    fn paint(&mut self, hdc: HDC, w: i32, h: i32) {
        self.paint_body(hdc, w, h);
        // The Dictionaries page says where files can go: dropped files are read where they sit.
        if self.view == View::Dictionaries {
            let mut p = Painter::new(hdc);
            let t = &DARK;
            let r = RECT { left: PAD, top: h - 92, right: w - PAD, bottom: h - 48 };
            p.fill(r, t.field);
            p.hline(r.left, r.right, r.top, t.sep);
            p.hline(r.left, r.right, r.bottom - 1, t.sep);
            p.vline(r.left, r.top, r.bottom, t.sep);
            p.vline(r.right - 1, r.top, r.bottom, t.sep);
            let msg = "Drop dictionary files or a folder here";
            let (tw2, th2) = p.measure_text(msg, 10.0, 400, false);
            p.text_at(msg, r.left + ((r.right - r.left) - tw2) / 2, r.top + ((r.bottom - r.top) - th2) / 2, 10.0, 400, false, t.dim, false);
        }
        if let Some((tip, r)) = self.tip {
            let mut p = Painter::new(hdc);
            let (tw, th) = p.measure_text(tip, 9.0, 400, false);
            let bw = tw + 14;
            let bx = r.left.min(w - bw - 4).max(4);
            let by = r.bottom + 4;
            let b = RECT { left: bx, top: by, right: bx + bw, bottom: by + 22 };
            p.fill(b, DARK.card);
            p.hline(b.left, b.right, b.top, DARK.sep);
            p.hline(b.left, b.right, b.bottom - 1, DARK.sep);
            p.text_at(tip, bx + 7, by + (22 - th) / 2, 9.0, 400, false, DARK.text, false);
        }
    }

    fn paint_body(&mut self, hdc: HDC, w: i32, h: i32) {
        let t0 = std::time::Instant::now();
        let mut p = Painter::new(hdc);
        let t = &DARK;
        p.fill(RECT { left: 0, top: 0, right: w, bottom: h }, t.bg);
        let show_tabs = self.tabs.len() > 1 && w >= 380;
        self.icons_h = if w >= ICON_MIN_W { ICON_H } else { 0 };
        self.shell = MENU_H + self.icons_h + SEARCH_H + if show_tabs { TABS_H } else { 0 } + BOOK_H;
        self.paint_shell(&mut p, w);

        if self.view == View::Search {
            let chips = self.chip_rects(&mut p, w);
            self.chips = chips;
        } else {
            self.chips.clear();
        }

        for (label, r) in self.chips.clone() {
            p.fill(r, t.card);
            let (_, th) = p.measure_text(&label, 10.5, 400, false);
            let rtl = crate::model::mostly_arabic(&label);
            p.text_at(&label, r.left + 11, r.top + (r.bottom - r.top - th) / 2, 10.5, 400, false, t.text, rtl);
        }
        // The history switch and the two dictionary buttons, at the right end of the chip row.
        let hr = w - PAD;
        let hy = self.shell;
        self.hist_chip = RECT { left: hr - 92, top: hy, right: hr, bottom: hy + 26 };
        self.add_file_chip = RECT { left: hr - 92 - 8 - 104, top: hy, right: hr - 92 - 8, bottom: hy + 26 };
        self.add_dir_chip =
            RECT { left: hr - 92 - 8 - 104 - 8 - 116, top: hy, right: hr - 92 - 8 - 104 - 8, bottom: hy + 26 };
        let on_search = self.view == View::Search;
        let mut chips: Vec<(RECT, &str)> = Vec::new();
        if on_search {
            chips.push((self.hist_chip, "History"));
            chips.push((self.add_file_chip, "Add files..."));
            chips.push((self.add_dir_chip, "Add folder..."));
        } else {
            self.hist_chip = RECT::default();
            self.add_file_chip = RECT::default();
            self.add_dir_chip = RECT::default();
        }
        for (r, label) in chips {
            p.fill(r, t.card);
            let (lw, lh) = p.measure_text(label, 10.5, 400, false);
            p.text_at(label, r.left + ((r.right - r.left) - lw) / 2, r.top + (26 - lh) / 2, 10.5, 400, false, t.text, false);
        }
        let top = self.page_top();
        p.hline(PAD, w - PAD, top - 6, t.sep);

        // A word the check can read back: drawn here, read by the same reader the hover uses.
        if let Some((bx, by, ref txt)) = self.probe {
            p.text_at(txt, bx, by, 34.0, 600, false, t.text, false);
        }

        match self.view {
            View::History => {
                self.paint_history(&mut p, w, h);
                self.t_paint = t0.elapsed().as_secs_f64() * 1000.0;
                return;
            }
            View::Dictionaries | View::Settings | View::Favourites | View::Quiz => {
                self.paint_pages(&mut p, w, h);
                self.t_paint = t0.elapsed().as_secs_f64() * 1000.0;
                return;
            }
            _ => {}
        }

        let col = (w - PAD * 2).max(160);
        unsafe {
            let saved = SaveDC(hdc);
            let rgn = CreateRectRgn(0, top, w, h);
            SelectClipRgn(hdc, rgn);
            let _ = DeleteObject(rgn);
            let mut y = top - self.scroll;
            for item in self.page.clone() {
                y += item.gap;
                if item.kind == Kind::Rule {
                    p.hline(PAD, w - PAD, y, t.sep);
                    y += 11;
                    continue;
                }
                if item.kind == Kind::Row {
                    let (_, hh) = p.row(&item.runs, PAD + item.indent, y, 10);
                    y += hh.max(p.px(20.0));
                    continue;
                }
                if item.kind == Kind::Pair {
                    let hh = p.pair(&item.runs, PAD + item.indent, y, col - item.indent, 16);
                    y += hh;
                    continue;
                }
                let x = PAD + item.indent;
                let ww = col - item.indent;
                for r in item.runs.iter() {
                    let hh = p.para(r, x, y, ww, item.rtl);
                    y += hh;
                }
            }
            RestoreDC(hdc, saved);
        }

        if !self.status.is_empty() {
            let s = self.status.clone();
            p.text_at(&s, PAD, h - 30, 10.5, 400, true, t.dim, false);
        }

        if self.show_popup && self.offscreen {
            let r = self.popup_rect;
            self.paint_popup(hdc, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
        self.t_paint = t0.elapsed().as_secs_f64() * 1000.0;
    }

    fn paint_popup(&mut self, hdc: HDC, x: i32, y: i32, w: i32, h: i32) {
        let mut p = Painter::new(hdc);
        let t = &DARK;
        p.fill(RECT { left: x, top: y, right: x + w, bottom: y + h }, t.card);
        p.hline(x, x + w, y, t.sep);
        p.hline(x, x + w, y + h - 1, t.sep);
        p.vline(x, y, y + h, t.sep);
        p.vline(x + w - 1, y, y + h, t.sep);
        let mut cy = y + 8;
        let col = w - 24;
        for item in self.popup_page.clone() {
            cy += item.gap;
            if item.kind == Kind::Row {
                let (_, hh) = p.row(&item.runs, x + 12, cy, 10);
                cy += hh.max(p.px(18.0));
                continue;
            }
            if item.kind == Kind::Pair {
                let hh = p.pair(&item.runs, x + 12 + item.indent, cy, col - item.indent, 12);
                cy += hh;
                continue;
            }
            for run in item.runs.iter() {
                let hh = p.para(run, x + 12 + item.indent, cy, col - item.indent, item.rtl);
                cy += hh;
            }
        }
    }

    fn build_popup(&mut self, word: &str) {
        let t0 = std::time::Instant::now();
        let mut t_mark = t0;
        let mut entry = match self.idx.as_ref() {
            Some(i) => i.exact(word),
            None => None,
        }
        .unwrap_or(Entry {
            head: word.to_string(),
            phonetic: String::new(),
            head_ar: String::new(),
            senses: Vec::new(),
            sources: Vec::new(),
        });
        if entry.head.is_empty() {
            entry.head = word.to_string();
        }
        let t_lookup = t_mark.elapsed().as_secs_f64() * 1000.0;
        t_mark = std::time::Instant::now();
        self.popup_page = ui::page(&entry, 3, &DARK);
        // One zoom value for the whole program: the card follows it like the page does.
        let pz = self.settings.zoom;
        if (pz - 1.0).abs() > 0.001 {
            for item in self.popup_page.iter_mut() {
                for r in item.runs.iter_mut() {
                    r.pt *= pz;
                }
            }
        }
        let t_page = t_mark.elapsed().as_secs_f64() * 1000.0;
        t_mark = std::time::Instant::now();
        let col = self.popup_w - 24;
        let h = measure(|p| self.measure_popup(p, col));
        let t_meas = t_mark.elapsed().as_secs_f64() * 1000.0;
        self.popup_h = (h + 14).clamp(48, 460);
        self.popup_word = word.to_string();
        self.t_popup = t0.elapsed().as_secs_f64() * 1000.0;
        self.note(&format!(
            "popup parts: lookup {:.2} page {:.2} measure {:.2} ms",
            t_lookup, t_page, t_meas
        ));
    }

    fn measure_popup(&mut self, p: &mut Painter, col: i32) -> i32 {
        let mut y = 8;
        for item in self.popup_page.clone() {
            y += item.gap;
            if item.kind == Kind::Row {
                let mut h = 0;
                for r in item.runs.iter() {
                    let (_, hh) = p.measure_text(&r.s, r.pt, r.weight, r.italic);
                    if hh > h {
                        h = hh;
                    }
                }
                y += h.max(p.px(18.0));
                continue;
            }
            if item.kind == Kind::Pair {
                y += p.measure_pair(&item.runs, col - item.indent, 12);
                continue;
            }
            for run in item.runs.iter() {
                y += p.measure_para(&run, col - item.indent, item.rtl);
            }
        }
        y
    }

    // ---- dump ----

    fn dump(&mut self, path: &str) {
        let mut s = String::new();
        s.push_str(&format!("HoverDict {} ui check\n", crate::VERSION));
        s.push_str(&format!("query: {}\n", self.query));
        s.push_str(&format!("count line: {}\n", self.count_line));
        s.push_str(&format!("matches: {}\n", self.hits.len() + if self.entry.is_some() { 1 } else { 0 }));
        s.push_str(&format!("chips: {}\n", self.chips.len()));
        s.push_str(&format!("index entries: {}\n", self.idx.as_ref().map(|i| i.count()).unwrap_or(0)));
        s.push_str(&format!("page blocks: {}\n", self.page.len()));
        s.push_str(&format!("page height: {}\n", self.page_h));
        s.push_str(&format!("timing index open: {:.2} ms\n", self.t_open));
        s.push_str(&format!("timing index build: {:.0} ms\n", self.t_build));
        s.push_str(&format!("timing search + layout: {:.2} ms\n", self.t_search));
        s.push_str(&format!("timing paint: {:.2} ms\n", self.t_paint));
        s.push_str(&format!("timing launch to ready: {:.1} ms\n", self.t_ready));
        s.push_str(&format!("timing popup build: {:.2} ms\n", self.t_popup));
        s.push_str(&format!("popup word: {}\n", self.popup_word));
        s.push_str(&format!("popup height: {}\n", self.popup_h));
        if let Some(e) = self.entry.as_ref() {
            s.push_str(&format!(
                "entry: {} | phonetic {} | pos {} | senses {} | head_ar {}\n",
                e.head,
                e.phonetic,
                e.senses.first().map(|x| x.pos.clone()).unwrap_or_default(),
                e.senses.len(),
                e.head_ar
            ));
            for (i, sn) in e.senses.iter().take(10).enumerate() {
                s.push_str(&format!("  sense {} [{}] {}\n", i + 1, sn.pos, sn.text));
                for a in sn.ar.iter() {
                    s.push_str(&format!("    ar {}\n", a));
                }
                if !sn.example.is_empty() {
                    s.push_str(&format!("    ex {}\n", sn.example));
                }
            }
        }
        for b in self.page.iter() {
            let txt: Vec<String> = b.runs.iter().map(|r| r.s.clone()).collect();
            s.push_str(&format!("block indent={} rtl={} | {}\n", b.indent, b.rtl, txt.join(" ")));
        }
        for l in self.log.iter() {
            s.push_str(&format!("log: {}\n", l));
        }
        let _ = std::fs::write(path, s);
    }
}

// ---------------- window ----------------

static mut APP: *mut App = std::ptr::null_mut();

unsafe fn app() -> &'static mut App {
    &mut *APP
}

unsafe fn edit_text(h: HWND) -> String {
    let n = GetWindowTextLengthW(h);
    if n <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (n + 1) as usize];
    let got = GetWindowTextW(h, &mut buf);
    String::from_utf16_lossy(&buf[..got as usize])
}

// A drop, taken in place: the file or folder is registered where it sits and read from there.
fn take_drop(hwnd: HWND, hd: windows::Win32::UI::Shell::HDROP) {
    let a = unsafe { app() };
    let mut added = 0;
    let mut refused: Vec<String> = Vec::new();
    let n = unsafe { windows::Win32::UI::Shell::DragQueryFileW(hd, 0xFFFFFFFF, None) };
    for i in 0..n {
        let len = unsafe { windows::Win32::UI::Shell::DragQueryFileW(hd, i, None) };
        let mut buf = vec![0u16; (len + 1) as usize];
        unsafe {
            windows::Win32::UI::Shell::DragQueryFileW(hd, i, Some(&mut buf));
        }
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        if path.is_dir() || is_dict_ext(&path) {
            add_extra(&path);
            added += 1;
        } else {
            refused.push(path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default());
        }
    }
    unsafe {
        windows::Win32::UI::Shell::DragFinish(hd);
    }
    let was_building = a.building;
    if added > 0 {
        a.reindex();
        a.dict_rows.clear();
        a.dict_table();
    }
    let re = format!("building was {} before reindex, now {}", was_building, a.building);
    a.status = if refused.is_empty() {
        match added {
            0 => format!("nothing was dropped; {}", re),
            1 => format!("added 1 dictionary, read from where it sits; {}", re),
            k => format!("added {} dictionaries, read from where they sit; {}", k, re),
        }
    } else if added == 0 {
        format!(
            "{} is not a dictionary this build reads: use .mdx, .ifo, .dsl, .dz, .xdxf or .tsv",
            refused.join(", ")
        )
    } else {
        format!(
            "added {}, refused {}: use .mdx, .ifo, .dsl, .dz, .xdxf or .tsv; {}",
            added,
            refused.join(", "),
            re
        )
    };
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
}

// The search box takes drops too, and hands them to the window.
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DROPFILES {
        let parent = GetParent(hwnd).unwrap_or_default();
        let _ = PostMessageW(parent, WM_DROPFILES, wp, lp);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let a = app();
            a.hwnd = hwnd;
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let e = match CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                100,
                30,
                hwnd,
                None,
                hinst,
                None,
            ) {
                Ok(h) => h,
                Err(_) => return LRESULT(0),
            };
            a.edit = e;
            windows::Win32::UI::Shell::DragAcceptFiles(e, true);
            SetWindowLongPtrW(e, GWLP_WNDPROC, edit_proc as usize as isize);
            let f = CreateFontW(
                -20,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_TT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
                PCWSTR(crate::ui::wide("Segoe UI").as_ptr()),
            );
            SendMessageW(e, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
            SetFocus(e);
            LRESULT(0)
        }
        WM_SIZE => {
            let a = app();
            let w = (lp.0 & 0xFFFF) as i32;
            if a.view == View::History {
                a.layout_history(w);
            }
            let field_w = (w - PAD * 2 - 44 - 92 - 104).max(120);
            SetWindowPos(a.edit, None, PAD + 8, MENU_H + a.icons_h + 20, field_w - 16, 28, SWP_NOZORDER);
            InvalidateRect(hwnd, None, true);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let a = app();
            a.offscreen = false;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            a.paint(hdc, rc.right, rc.bottom);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let hdc = HDC(wp.0 as *mut std::ffi::c_void);
            let t = &DARK;
            SetTextColor(hdc, t.text);
            SetBkColor(hdc, t.field);
            let b = CreateSolidBrush(t.field);
            LRESULT(b.0 as isize)
        }
        WM_COMMAND => {
            let code = ((wp.0 >> 16) & 0xFFFF) as u32;
            if code == 0 {
                let id = (wp.0 & 0xFFFF) as u16;
                let a = app();
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                do_command(a, hwnd, id, rc.right);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if code == EN_CHANGE {
                let a = app();
                a.view = View::Search;
                a.query = edit_text(a.edit);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                a.run_search(rc.right);
                InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wp.0 as u16;
            let a = app();
            if vk == VK_ESCAPE.0 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
            } else if vk == VK_F9.0 {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                if a.view == View::History {
                    a.view = View::Search;
                    a.run_search(rc.right);
                } else {
                    a.open_history(rc.right);
                }
                InvalidateRect(hwnd, None, false);
            } else if vk == VK_RETURN.0 {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                a.run_search(rc.right);
                InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let d = ((wp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            if (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 {
                a.set_zoom(a.settings.zoom + if d > 0 { 0.1 } else { -0.1 }, hwnd);
                return LRESULT(0);
            }
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let vis = rc.bottom - a.page_top();
            let max = (a.page_h - vis).max(0);
            a.scroll = (a.scroll - d / 120 * 70).clamp(0, max);
            InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            if a.show_popup && a.settings.panel != 2 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
                a.last_hover.clear();
            }
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let w = rc.right;
            // the menu bar and its open dropdown come first
            let mut title_hit: Option<usize> = None;
            for (i, r) in a.menu_rects.clone().iter().enumerate() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    title_hit = Some(i);
                }
            }
            if let Some(i) = title_hit {
                a.menu_open = if a.menu_open == Some(i) { None } else { Some(i) };
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut item_hit: Option<u16> = None;
            for (id, r) in a.drop_rects.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    item_hit = Some(id);
                }
            }
            if let Some(id) = item_hit {
                a.menu_open = None;
                do_command(a, hwnd, id, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if a.menu_open.is_some() {
                a.menu_open = None;
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            // the shell next: icon bar, tabs, new tab, close tab
            let mut hit: Option<u16> = None;
            for (id, r) in a.icon_rects.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    hit = Some(id);
                }
            }
            if let Some(id) = hit {
                do_command(a, hwnd, id, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut cross: Option<usize> = None;
            for (i, cr) in a.closetab_rects.clone() {
                if x >= cr.left && x <= cr.right && y >= cr.top && y <= cr.bottom {
                    cross = Some(i);
                }
            }
            if let Some(i) = cross {
                a.close_tab_at(i, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut pin_hit: Option<u16> = None;
            for (id, r) in a.pin_btn.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    pin_hit = Some(id);
                }
            }
            if let Some(id) = pin_hit {
                do_command(a, hwnd, id, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let nr = a.newtab_rect;
            if x >= nr.left && x <= nr.right && y >= nr.top && y <= nr.bottom {
                a.new_tab(w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let mut tab_hit: Option<usize> = None;
            for (i, r) in a.tab_rects.clone() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    tab_hit = Some(i);
                }
            }
            if let Some(i) = tab_hit {
                a.switch_tab(i, w);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let ad = a.add_dir_chip;
            if x >= ad.left && x <= ad.right && y >= ad.top && y <= ad.bottom {
                if let Some(folder) = pick_folder(hwnd) {
                    add_extra(&folder);
                    a.reindex();
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let af = a.add_file_chip;
            if x >= af.left && x <= af.right && y >= af.top && y <= af.bottom {
                let picks = pick_files(hwnd);
                if !picks.is_empty() {
                    for f in picks.iter() {
                        add_extra(f);
                    }
                    a.reindex();
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let hc = a.hist_chip;
            if x >= hc.left && x <= hc.right && y >= hc.top && y <= hc.bottom {
                if a.view == View::History {
                    a.view = View::Search;
                    a.run_search(w);
                } else {
                    a.open_history(w);
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if a.view == View::History {
                let mut hit: Option<(usize, bool)> = None;
                for (i, (_, r, s)) in a.hist_rows.iter().enumerate() {
                    if x >= s.left && x <= s.right && y >= s.top && y <= s.bottom {
                        hit = Some((i, true));
                    } else if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        hit = Some((i, false));
                    }
                }
                if let Some((i, star)) = hit {
                    let idx = a.hist_off + i;
                    if idx < a.hist.len() {
                        let word = a.hist[idx].word.clone();
                        if star {
                            let on = a.hist_mem.contains(&word.to_lowercase());
                            let _ = store::set_state(&word, if on { "" } else { "tolearn" });
                            if on {
                                a.hist_mem.remove(&word.to_lowercase());
                            } else {
                                a.hist_mem.insert(word.to_lowercase());
                            }
                        } else {
                            a.query = word;
                            a.view = View::Search;
                            SetWindowTextW(a.edit, PCWSTR(crate::ui::wide(&a.query).as_ptr()));
                            a.run_search(w);
                            SetFocus(a.edit);
                        }
                    }
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if matches!(a.view, View::Dictionaries | View::Settings | View::Favourites | View::Quiz) {
                let mut bhit: Option<u16> = None;
                for (id, r) in a.page_btn.clone() {
                    if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        bhit = Some(id);
                    }
                }
                if let Some(id) = bhit {
                    page_button(a, hwnd, id, w);
                    InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                let mut rhit: Option<usize> = None;
                for (i, r) in a.page_row.clone() {
                    if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        rhit = Some(i);
                    }
                }
                if let Some(i) = rhit {
                    page_row_click(a, hwnd, i, w);
                    InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let bx = w - PAD - 92;
            if x >= bx - 44 && x <= bx - 6 && y >= MENU_H + a.icons_h + 14 && y <= MENU_H + a.icons_h + 50 {
                a.query.clear();
                SetWindowTextW(a.edit, w!(""));
                a.run_search(w);
                SetFocus(a.edit);
            } else if x >= bx && y >= MENU_H + a.icons_h + 14 && y <= MENU_H + a.icons_h + 50 {
                a.run_search(w);
            } else {
                let mut picked: Option<String> = None;
                for (label, r) in a.chips.iter() {
                    if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                        picked = Some(label.clone());
                    }
                }
                if let Some(label) = picked {
                    a.query = label;
                    SetWindowTextW(a.edit, PCWSTR(crate::ui::wide(&a.query).as_ptr()));
                    a.run_search(w);
                }
            }
            InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DROPFILES => {
            take_drop(hwnd, windows::Win32::UI::Shell::HDROP(wp.0 as *mut std::ffi::c_void));
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            let mut hit: Option<(u16, RECT, &'static str)> = None;
            for (id, r, tip) in a.icon_tips.iter() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    hit = Some((*id, *r, *tip));
                }
            }
            let now = crate::hover::now_ms();
            if a.hover_icon != hit.map(|h| h.0) {
                a.hover_icon = hit.map(|h| h.0);
                a.hover_since = now;
                a.tip = None;
                InvalidateRect(hwnd, None, false);
            } else if let Some((_, r, tip)) = hit {
                if a.tip.is_none() && now - a.hover_since > 500 {
                    a.tip = Some((tip, r));
                    InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            hover_tick();
            LRESULT(0)
        }
        WM_SCAN => {
            let a = app();
            a.scanning = false;
            let found = SCAN.lock().ok().and_then(|mut g| g.take()).unwrap_or_default();
            if found.is_empty() {
                a.status = "no dictionaries found - use Add files or Add folder".into();
            } else {
                for f in found.iter() {
                    add_extra(f);
                }
                a.status = format!("found {} dictionaries in your folders", found.len());
                a.note(&format!("profile scan: {} files", found.len()));
                a.reindex();
            }
            InvalidateRect(a.hwnd, None, false);
            LRESULT(0)
        }
        WM_INDEXED => {
            let a = app();
            let info = BUILD.lock().ok().and_then(|mut g| g.take());
            a.building = false;
            a.status.clear();
            if let Some((entries, files, ms)) = info {
                a.note(&format!("index built: files {} entries {} in {:.0} ms", files, entries, ms));
                if entries == 0 {
                    a.start_scan();
                }
            }
            let t0 = std::time::Instant::now();
            a.open_index();
            a.t_open = t0.elapsed().as_secs_f64() * 1000.0;
            let mut rc = RECT::default();
            let _ = GetClientRect(a.hwnd, &mut rc);
            let w = rc.right - rc.left;
            if a.query.is_empty() {
                a.welcome_page(w);
            } else {
                a.run_search(w);
            }
            InvalidateRect(a.hwnd, None, false);
            LRESULT(0)
        }
        WM_HOVER => {
            let word = String::from_raw_parts(lp.0 as *mut u8, wp.0, wp.0);
            let a = app();
            a.hover_busy = false;
            if let Ok(mut log) = crate::hover::OCRLOG.lock() {
                for l in log.iter() {
                    a.note(l);
                }
                log.clear();
            }
            if !word.is_empty() && word != a.last_hover {
                a.last_hover = word.clone();
                let t0 = std::time::Instant::now();
                if a.popup.is_invalid() {
                    a.popup = unsafe { make_popup(a.hwnd) };
                }
                // The box is on screen the moment the dwell ends: nothing is measured
                // or looked up before it appears, so no work sits in front of it.
                let (cx, cy) = crate::hover::cursor();
                let pw = a.popup_w;
                let mut ph = 96;
                let mut px = cx + 18;
                let mut py = cy + 22;
                let mon_w = GetSystemMetrics(SM_CXSCREEN);
                let mon_h = GetSystemMetrics(SM_CYSCREEN);
                if px + pw > mon_w {
                    px = cx - pw - 18;
                }
                if py + ph > mon_h {
                    py = cy - ph - 18;
                }
                SetWindowPos(a.popup, HWND_TOPMOST, px, py, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                InvalidateRect(a.popup, None, true);
                a.popup_shown_at = crate::hover::now_ms();
                let shown = t0.elapsed().as_secs_f64() * 1000.0;
                // Then the page, and the box grows to fit it.
                a.build_popup(&word);
                ph = a.popup_h;
                if py + ph > mon_h {
                    py = cy - ph - 18;
                }
                SetWindowPos(a.popup, HWND_TOPMOST, px, py, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                InvalidateRect(a.popup, None, true);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                a.note(&format!(
                    "hover: {} popup shown at {:.2} ms, filled at {:.2} ms",
                    word, shown, ms
                ));
                a.t_popup = ms;
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let a = app();
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            a.paint_popup(hdc, 0, 0, rc.right, rc.bottom);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn make_popup(parent: HWND) -> HWND {
    let hinst = GetModuleHandleW(None).unwrap_or_default();
    CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("HoverDictPopup"),
        w!(""),
        WS_POPUP,
        0,
        0,
        420,
        200,
        parent,
        None,
        hinst,
        None,
    )
    .unwrap_or_default()
}

fn hover_tick() {
    unsafe {
        let a = app();
        if !a.hover_on || a.hover_busy {
            return;
        }
        let (x, y) = crate::hover::cursor();
        let now = crate::hover::now_ms();
        if (x - a.dwell_pt.0).abs() > 4 || (y - a.dwell_pt.1).abs() > 4 {
            a.dwell_pt = (x, y);
            a.dwell_start = now;
            if a.show_popup && a.settings.panel == 0 && now - a.popup_shown_at > 400 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
                a.last_hover.clear();
            }
            return;
        }
        if a.dwell_start == 0 {
            a.dwell_start = now;
            return;
        }
        if now - a.dwell_start < a.settings.dwell_ms {
            return;
        }
        a.hover_busy = true;
        let hwnd_raw = a.hwnd.0 as isize;
        let ocr_on = a.settings.ocr;
        let avoid = a.popup_rect;
        let lang = LANGS[a.settings.lang as usize % 7].to_string();
        std::thread::spawn(move || {
            let mut word = crate::hover::word_at(x, y).unwrap_or_default();
            if word.is_empty() && ocr_on {
                // Nothing exposes the word, so the reader gets it off the screen. It runs
                // on its own thread, warm, and posts the word back when it has it.
                let tag = match lang.as_str() {
                    "Arabic" => "ar",
                    "English" => "en-US",
                    "French" => "fr",
                    "Spanish" => "es",
                    "German" => "de",
                    "Turkish" => "tr",
                    "Russian" => "ru",
                    _ => "en-US",
                };
                crate::ocr::request(hwnd_raw, x, y, avoid, &[tag.to_string(), "en-US".to_string(), "ar".to_string()]);
                return;
            }
            let b = word.into_bytes();
            let n = b.len();
            let ptr = Box::into_raw(b.into_boxed_slice()) as *mut u8;
            unsafe {
                PostMessageW(HWND(hwnd_raw as *mut std::ffi::c_void), WM_HOVER, WPARAM(n), LPARAM(ptr as isize));
            }
        });
    }
}

// ---------------- run ----------------

// ---- what the menu and the icon bar do ----
// ---- the list pages: Dictionaries, Settings, Favourites, Quiz ----

pub fn tab_title(word: &str) -> String {
    let w = word.trim();
    if w.is_empty() {
        "Search".to_string()
    } else {
        cut(w, 15)
    }
}

pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(n).collect();
        out.push('\u{2026}');
        out
    }
}

#[derive(Clone)]
pub struct Fav {
    pub word: String,
    pub meaning: String,
    pub saved: String,
}

#[derive(Clone, Default)]
pub struct Quiz {
    pub q: String,
    pub opts: Vec<String>,
    pub answer: usize,
    pub meaning: String,
    pub score: i32,
    pub asked: i32,
    pub picked: Option<usize>,
}

const PBTN_H: i32 = 26;

pub const TRIGGERS: [&str; 4] = ["Hold Ctrl", "Hold Alt", "Hold Shift", "Hover only"];
pub const LANGS: [&str; 7] = ["Arabic", "English", "French", "Spanish", "German", "Turkish", "Russian"];
pub const PANELS: [&str; 3] = ["auto", "click", "pin"];
pub const THEMES: [&str; 4] = ["Dark", "Light", "Verbace-like", "Custom colours"];
pub const FONTS: [&str; 4] = ["Segoe UI", "Tahoma", "Arial", "Times New Roman"];
pub const SIZES: [&str; 4] = ["75", "100", "125", "150"];
pub const DELAYS: [&str; 4] = ["250", "450", "700", "1000"];
pub const VOICES: [&str; 3] = ["System default", "Microsoft David", "Microsoft Zira"];
pub const COLOURS: [&str; 3] = ["Theme colour", "White", "Black"];

// A word list line in rust-dicts.txt, dropped when a dictionary is removed.
pub fn remove_extra(folder: &str) -> bool {
    let f = match crate::app::dictpaths::extra_list_path() {
        Some(f) => f,
        None => return false,
    };
    let t = match std::fs::read_to_string(&f) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let keep: Vec<String> = t.lines().filter(|l| !l.trim().eq_ignore_ascii_case(folder)).map(|l| l.to_string()).collect();
    if keep.len() == t.lines().count() {
        return false;
    }
    let mut out = String::new();
    for l in keep {
        out.push_str(&l);
        out.push('\n');
    }
    let _ = std::fs::write(&f, out);
    true
}

pub fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs / 86400);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl App {
    fn fit(&mut self, p: &mut Painter, s: &str, pt: f32, maxw: i32) -> String {
        if p.measure_text(s, pt, 400, false).0 <= maxw {
            return s.to_string();
        }
        let mut out = String::new();
        for ch in s.chars() {
            let test = format!("{}\u{2026}", out);
            if p.measure_text(&test, pt, 400, false).0 > maxw {
                break;
            }
            out.push(ch);
        }
        out.push('\u{2026}');
        out
    }

    fn page_title(&mut self, p: &mut Painter, y: i32, title: &str, sub: &str) -> i32 {
        let t = &DARK;
        let (tw, th) = p.measure_text(title, 15.0, 700, false);
        p.text_at(title, PAD, y, 15.0, 700, false, t.text, false);
        if !sub.is_empty() {
            p.text_at(sub, PAD + tw + 12, y + th - 13, 9.5, 400, false, t.dim, false);
        }
        y + th + 10
    }

    fn table(
        &mut self,
        p: &mut Painter,
        w: i32,
        y0: i32,
        cols: &[(&str, i32)],
        rows: &[Vec<String>],
        sel: Option<usize>,
    ) -> i32 {
        let t = &DARK;
        let mut y = y0;
        p.fill(RECT { left: 0, top: y, right: w, bottom: y + 22 }, t.card);
        let mut x = PAD;
        for (name, cw) in cols.iter() {
            let (_, hh) = p.measure_text(name, 9.5, 700, false);
            p.text_at(name, x + 8, y + (22 - hh) / 2, 9.5, 700, false, t.dim, false);
            x += *cw;
        }
        y += 22;
        for (i, row) in rows.iter().enumerate() {
            let r = RECT { left: 0, top: y, right: w, bottom: y + 24 };
            if sel == Some(i) {
                p.fill(r, t.card);
            }
            let mut x = PAD;
            for (c, cell) in row.iter().enumerate() {
                let cw = cols.get(c).map(|v| v.1).unwrap_or(120);
                let (_, hh) = p.measure_text(cell, 10.0, 400, false);
                let rtl = crate::model::mostly_arabic(cell);
                let fg = if c == 0 { t.text } else { t.dim };
                p.text_at(cell, x + 8, y + (24 - hh) / 2, 10.0, 400, false, fg, rtl);
                x += cw;
            }
            p.hline(0, w, y + 23, t.sep);
            self.page_row.push((i, r));
            y += 24;
        }
        y + 4
    }

    fn buttons(&mut self, p: &mut Painter, y: i32, items: &[(u16, &str, bool)]) -> i32 {
        let t = &DARK;
        let mut x = PAD;
        for (id, label, on) in items.iter() {
            let (tw, th) = p.measure_text(label, 10.0, 400, false);
            let bw = tw + 24;
            let r = RECT { left: x, top: y, right: x + bw, bottom: y + PBTN_H };
            p.fill(r, if *on { t.card } else { t.bg });
            let fg = if *on { t.text } else { t.dim };
            p.text_at(label, r.left + 12, r.top + (PBTN_H - th) / 2, 10.0, 400, false, fg, false);
            if *on {
                self.page_btn.push((*id, r));
            }
            x += bw + 6;
        }
        y + PBTN_H + 8
    }

    fn hint(&mut self, p: &mut Painter, w: i32, y: i32, text: &str) -> i32 {
        let t = &DARK;
        let run = Run { s: text.to_string(), pt: 9.5, weight: 400, italic: false, color: t.dim };
        p.para(&run, PAD, y, (w - PAD * 2).max(200), false)
    }

    fn dict_paths(&self) -> Vec<PathBuf> {
        self.all_files()
    }

    fn dict_table(&mut self) {
        let mut rows = Vec::new();
        for f in self.all_files() {
            let name = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let mut ext = f.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "dz" {
                ext = "dz".to_string();
            }
            let kind = match ext.as_str() {
                "mdx" => "MDict",
                "dsl" => "Lingvo DSL",
                "dz" => "Lingvo DSL",
                "ifo" => "StarDict",
                "xdxf" => "XDXF",
                "tsv" => "TSV",
                "csv" => "CSV",
                "json" => "JSON",
                "txt" => "Text",
                _ => "Other",
            }
            .to_string();
            let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
            let human = if size >= 1024 * 1024 {
                format!("{:.1} MB", size as f64 / 1048576.0)
            } else {
                format!("{} KB", (size / 1024).max(1))
            };
            let folder = f.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            rows.push((name, kind, human, folder));
        }
        self.dict_rows = rows;
    }

    fn settings_rows(&self) -> Vec<(String, String, Vec<String>)> {
        let s = &self.settings;
        let onoff = |b: bool| vec![if b { "On".to_string() } else { "Off".to_string() }];
        let opts = |list: &[&str]| list.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        vec![
            ("Hover lookup enabled".to_string(), if s.hover { "On" } else { "Off" }.to_string(), onoff(s.hover)),
            ("Trigger key".to_string(), TRIGGERS[s.trigger as usize % 4].to_string(), opts(&TRIGGERS)),
            ("Translate to".to_string(), LANGS[s.lang as usize % 7].to_string(), opts(&LANGS)),
            ("Hover delay".to_string(), format!("{} ms", s.dwell_ms), opts(&DELAYS)),
            ("Hover panel".to_string(), PANELS[s.panel as usize % 3].to_string(), opts(&PANELS)),
            ("Use online sources too (optional extras, needs internet)".to_string(), if s.use_online { "On" } else { "Off" }.to_string(), onoff(s.use_online)),
            ("Online: also translate definitions and example sentences into the target language".to_string(), if !s.use_online { "needs online sources".to_string() } else if s.online_defs { "On".to_string() } else { "Off".to_string() }, onoff(s.online_defs)),
            ("Pronounce the word when I search".to_string(), if s.pronounce_auto { "On" } else { "Off" }.to_string(), onoff(s.pronounce_auto)),
            ("Popup font".to_string(), s.popup_font.clone(), opts(&FONTS)),
            ("Popup text size %".to_string(), format!("{}", s.popup_size), opts(&SIZES)),
            ("Popup text colour".to_string(), COLOURS[s.popup_color as usize % 3].to_string(), opts(&COLOURS)),
            ("Compact popup: meaning only".to_string(), if s.compact_popup { "On" } else { "Off" }.to_string(), onoff(s.compact_popup)),
            ("Compact window (Ctrl+M)".to_string(), if s.compact_window { "On" } else { "Off" }.to_string(), onoff(s.compact_window)),

            ("Read words from the screen (OCR)".to_string(), if s.ocr { "On" } else { "Off" }.to_string(), onoff(s.ocr)),
            ("Start with Windows".to_string(), if s.start_windows { "On" } else { "Off" }.to_string(), onoff(s.start_windows)),
            ("Theme".to_string(), THEMES[s.theme as usize % 4].to_string(), opts(&THEMES)),
            ("Voice (Windows)".to_string(), VOICES[s.voice as usize % 3].to_string(), opts(&VOICES)),
            ("Speech speed".to_string(), format!("{}", s.speech_rate), opts(&["-2", "-1", "0", "1", "2"])),
            ("Audio folder".to_string(), if s.audio_dir.is_empty() { "(none)".to_string() } else { s.audio_dir.clone() }, Vec::new()),
            ("External TTS command".to_string(), if s.tts_cmd.is_empty() { "(none)".to_string() } else { s.tts_cmd.clone() }, Vec::new()),
        ]
    }

    fn apply_setting(&mut self, i: usize) {
        let s = &mut self.settings;
        let cycle = |v: u8, n: usize| -> u8 { ((v as usize + 1) % n) as u8 };
        match i {
            0 => s.hover = !s.hover,
            1 => s.trigger = cycle(s.trigger, 4),
            2 => s.lang = cycle(s.lang, 7),
            3 => {
                let cur = DELAYS.iter().position(|x| x.parse::<i64>().map(|v| v == s.dwell_ms).unwrap_or(false)).unwrap_or(1);
                let next = (cur + 1) % DELAYS.len();
                s.dwell_ms = DELAYS[next].parse().unwrap_or(450);
            }
            4 => s.panel = cycle(s.panel, 3),
            5 => s.use_online = !s.use_online,
            6 => {
                if s.use_online {
                    s.online_defs = !s.online_defs;
                }
            }
            7 => s.pronounce_auto = !s.pronounce_auto,
            8 => {
                let cur = FONTS.iter().position(|x| *x == s.popup_font).unwrap_or(0);
                s.popup_font = FONTS[(cur + 1) % FONTS.len()].to_string();
            }
            9 => {
                let cur = SIZES.iter().position(|x| x.parse::<i32>().map(|v| v == s.popup_size).unwrap_or(false)).unwrap_or(1);
                s.popup_size = SIZES[(cur + 1) % SIZES.len()].parse().unwrap_or(100);
            }
            10 => s.popup_color = cycle(s.popup_color, 3),
            11 => s.compact_popup = !s.compact_popup,
            12 => s.compact_window = !s.compact_window,
            13 => s.ocr = !s.ocr,
            14 => s.start_windows = !s.start_windows,
            15 => s.theme = cycle(s.theme, 4),
            16 => s.voice = cycle(s.voice, 3),
            17 => {
                s.speech_rate += 1;
                if s.speech_rate > 2 {
                    s.speech_rate = -2;
                }
            }
            18 => {
                s.audio_dir.clear();
            }
            19 => {
                s.tts_cmd.clear();
            }
            _ => {}
        }
        self.save_now();
    }

    fn save_now(&mut self) {
        self.settings.pins = self.pins.clone();
        store::save_settings(&self.dir, &self.settings);
    }

    fn save_current(&mut self) -> bool {
        let e = match self.entry.clone() {
            Some(e) => e,
            None => {
                self.status = "nothing to save: search a word first".to_string();
                return false;
            }
        };
        if self.favs.iter().any(|f| f.word.eq_ignore_ascii_case(&e.head)) {
            self.status = format!("{} is already in the favourites", e.head);
            return false;
        }
        let meaning = e.senses.first().map(|x| x.text.clone()).unwrap_or_default();
        self.favs.insert(0, Fav { word: e.head.clone(), meaning, saved: stamp() });
        store::save_favs(&self.dir, &self.favs);
        self.status = format!("saved {}", e.head);
        true
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    fn new_question(&mut self) {
        let mut pool: Vec<(String, String)> = Vec::new();
        for f in self.favs.iter() {
            if !f.meaning.is_empty() {
                pool.push((f.word.clone(), f.meaning.clone()));
            }
        }
        if pool.len() < 4 {
            let extra: Vec<(String, String)> = match self.idx.as_ref() {
                Some(idx) => idx
                    .prefix("", 60)
                    .into_iter()
                    .filter_map(|(h, e)| e.senses.first().map(|x| (h, x.text.clone())))
                    .filter(|(_, t)| !t.is_empty())
                    .collect(),
                None => Vec::new(),
            };
            for x in extra {
                if pool.len() >= 24 {
                    break;
                }
                if !pool.iter().any(|y| y.0.eq_ignore_ascii_case(&x.0)) {
                    pool.push(x);
                }
            }
        }
        if pool.len() < 4 {
            self.quiz = Quiz::default();
            return;
        }
        let mut seed = self.next_rand() as usize;
        if seed == 0 {
            seed = 1;
        }
        let pick = seed % pool.len();
        let mut others: Vec<usize> = (0..pool.len()).filter(|i| *i != pick).collect();
        for i in (1..others.len()).rev() {
            let j = (seed / (i + 3)) % (i + 1);
            others.swap(i, j);
        }
        let mut opts: Vec<String> = vec![cut(&pool[pick].1, 110)];
        for k in 0..3 {
            if let Some(ix) = others.get(k) {
                opts.push(cut(&pool[*ix].1, 110));
            }
        }
        let rot = seed % opts.len();
        opts.rotate_left(rot);
        let answer = (opts.len() - rot) % opts.len();
        let score = self.quiz.score;
        let asked = self.quiz.asked;
        self.quiz = Quiz {
            q: pool[pick].0.clone(),
            opts,
            answer,
            meaning: pool[pick].1.clone(),
            score,
            asked,
            picked: None,
        };
    }

    fn paint_pages(&mut self, p: &mut Painter, w: i32, h: i32) {
        self.page_btn.clear();
        self.page_row.clear();
        let t = &DARK;
        let mut y = self.page_top() + 6;
        match self.view {
            View::Dictionaries => {
                if self.dict_rows.is_empty() {
                    self.dict_table();
                }
                let n = self.idx.as_ref().map(|i| i.n).unwrap_or(0);
                let sub = format!("{} files, {} entries", self.dict_rows.len(), n);
                y = self.page_title(p, y, "Dictionaries", &sub);
                let folder_w = (w - PAD * 2 - 510).max(120);
                let cols = [("File", 320), ("Type", 100), ("Size", 90), ("Folder", folder_w)];
                let src = self.dict_rows.clone();
                let mut rows: Vec<Vec<String>> = Vec::new();
                for r in src.iter() {
                    rows.push(vec![
                        self.fit(p, &r.0, 10.0, 300),
                        self.fit(p, &r.1, 10.0, 84),
                        self.fit(p, &r.2, 10.0, 74),
                        self.fit(p, &r.3, 10.0, folder_w - 16),
                    ]);
                }
                y = self.table(p, w, y, &cols, &rows, self.dict_sel);
                y += 6;
                let has_sel = self.dict_sel.is_some();
                y = self.buttons(
                    p,
                    y,
                    &[
                        (CMD_PACKS, "Pack manager...", false),
                        (CMD_ADD_FOLDER, "Choose folder...", true),
                        (CMD_ADD_FILES, "Add dictionary...", true),
                        (CMD_REMOVE_DICT, "Remove selected", has_sel),
                        (CMD_OPEN_DICT_DIR, "Open folder", true),
                        (CMD_RELOAD_DICTS, "Reload", true),
                    ],
                );
                let hint = "Supported formats: Lingvo DSL (.dsl, .dsl.dz), .tsv, .txt, .csv, .json, StarDict (.ifo with .idx and .dict or .dict.dz), XDXF (.xdxf), MDict (.mdx, including files that only encrypt their index). Babylon .bgl and SQLite are not supported.";
                y = self.hint(p, w, y, hint);
                let _ = y;
                let foot = format!("Data folder: {}", self.dir.to_string_lossy());
                let f = self.fit(p, &foot, 9.0, w - PAD * 2);
                p.text_at(&f, PAD, h - 24, 9.0, 400, false, t.dim, false);
            }
            View::Settings => {
                y = self.page_title(p, y, "Settings", "saved to hoverdict.json in the data folder");
                let rows = self.settings_rows();
                let label_w = (w - PAD * 2 - 260).max(160);
                y -= 4;
                for (i, (label, value, opts)) in rows.iter().enumerate() {
                    let lab = self.fit(p, label, 10.0, label_w);
                    p.text_at(&lab, PAD, y + 7, 10.0, 400, false, t.text, false);
                    let vtxt = if opts.len() > 1 {
                        format!("{} \u{25be}", value)
                    } else {
                        value.clone()
                    };
                    let (vw, vh) = p.measure_text(&vtxt, 10.0, 400, false);
                    let vr = RECT { left: w - PAD - vw.max(96) - 20, top: y + 2, right: w - PAD, bottom: y + 22 };
                    p.fill(vr, t.card);
                    p.text_at(&vtxt, vr.left + 10, y + (24 - vh) / 2 - 2, 10.0, 400, false, t.text, false);
                    p.hline(PAD, w - PAD, y + 23, t.sep);
                    self.page_row.push((i, RECT { left: 0, top: y, right: w, bottom: y + 23 }));
                    y += 23;
                }
                let foot = format!(
                    "Data folder: {}    Wiktionary CC BY-SA 4.0, WordNet 3.0, Tatoeba CC BY 2.0 FR, Arabic WordNet CC BY-SA 3.0, CMUdict BSD",
                    self.dir.to_string_lossy()
                );
                let f = self.fit(p, &foot, 9.0, w - PAD * 2);
                p.text_at(&f, PAD, h - 24, 9.0, 400, false, t.dim, false);
            }
            View::Favourites => {
                let total = self.favs.len();
                y = self.page_title(p, y, "Favourites", &format!("{} words", total));
                let list = self.favs.clone();
                self.fav_rows.clear();
                let meaning_w = (w - PAD * 2 - 540).max(140);
                let cols = [("Word", 220), ("Meaning", meaning_w), ("Saved", 110), ("State", 110)];
                let mut rows: Vec<Vec<String>> = Vec::new();
                for (i, f) in list.iter().enumerate() {
                    let state = store::saved_state(&f.word);
                    let ok = match self.fav_filter {
                        1 => state == "tolearn",
                        2 => !state.is_empty() && state != "tolearn",
                        _ => true,
                    };
                    if !ok {
                        continue;
                    }
                    let state_name = match state.as_str() {
                        "tolearn" => "to learn",
                        "known" => "known",
                        "special" => "special",
                        "" => "saved",
                        other => other,
                    };
                    rows.push(vec![
                        self.fit(p, &f.word, 10.0, 200),
                        self.fit(p, &f.meaning, 10.0, meaning_w - 16),
                        self.fit(p, &f.saved, 10.0, 96),
                        self.fit(p, state_name, 10.0, 96),
                    ]);
                    self.fav_rows.push(i);
                }
                let sel_row = self.fav_sel.and_then(|s| self.fav_rows.iter().position(|x| *x == s));
                y = self.table(p, w, y, &cols, &rows, sel_row);
                y += 6;
                let fname = ["All words", "To learn", "Known"][self.fav_filter as usize % 3];
                let has_sel = self.fav_sel.is_some();
                y = self.buttons(
                    p,
                    y,
                    &[
                        (CMD_FAV_OPEN, "Open", has_sel),
                        (CMD_FAV_LOOKUP, "Look up the selected word", has_sel),
                        (CMD_FAV_DELETE, "Delete", has_sel),
                        (CMD_FAV_EXPORT, "Export...", false),
                        (CMD_FAV_FILTER, fname, true),
                    ],
                );
                let _ = y;
                let foot = format!("Show {} words   saved.tsv in {}", rows.len(), self.dir.to_string_lossy());
                let f = self.fit(p, &foot, 9.0, w - PAD * 2);
                p.text_at(&f, PAD, h - 24, 9.0, 400, false, t.dim, false);
            }
            View::Quiz => {
                y = self.page_title(p, y, "Quiz: pick the right meaning", "");
                let q = self.quiz.clone();
                if q.opts.is_empty() {
                    y = self.hint(p, w, y + 8, "Add a few words to the favourites first: the quiz is built from them.");
                } else {
                    p.text_at(&q.q, PAD, y + 8, 20.0, 700, false, t.text, false);
                    y += 48;
                    for (i, opt) in q.opts.iter().enumerate() {
                        let r = RECT { left: PAD, top: y, right: w - PAD, bottom: y + 30 };
                        let good = q.picked.is_some() && i == q.answer;
                        let chosen = q.picked == Some(i);
                        if good || chosen {
                            p.fill(r, t.card);
                        }
                        p.hline(PAD, w - PAD, y + 29, t.sep);
                        let fg = if good { t.accent } else if chosen { t.dim } else { t.text };
                        p.text_at(opt, PAD + 12, y + 8, 10.5, 400, false, fg, crate::model::mostly_arabic(opt));
                        if q.picked.is_some() {
                            let mark = if good { "\u{2713} right" } else if chosen { "\u{2717} wrong" } else { "" };
                            if !mark.is_empty() {
                                let (mw, mh) = p.measure_text(mark, 10.0, 700, false);
                                let mg = if good { t.accent } else { t.dim };
                                p.text_at(mark, w - PAD - mw - 6, y + (30 - mh) / 2, 10.0, 700, false, mg, false);
                            }
                        }
                        if q.picked.is_none() {
                            self.page_btn.push((CMD_QUIZ_ANSWER + i as u16, r));
                        }
                        y += 32;
                    }
                    y += 4;
                    let line = format!("Score: {} of {}", q.score, q.asked);
                    p.text_at(&line, PAD, y, 10.5, 700, false, t.dim, false);
                    y += 24;
                    y = self.buttons(
                        p,
                        y,
                        &[(CMD_QUIZ_NEXT, "Next question", true), (CMD_SPEAK, "Pronounce the question word", false)],
                    );
                    if q.picked.is_some() {
                        let m = format!("Meaning: {}", q.meaning);
                        y = self.hint(p, w, y, &m);
                    }
                    let _ = y;
                }
            }
            _ => {}
        }
    }
}

fn page_row_click(a: &mut App, _hwnd: HWND, i: usize, _w: i32) {
    match a.view {
        View::Dictionaries => {
            a.dict_sel = if a.dict_sel == Some(i) { None } else { Some(i) };
        }
        View::Settings => a.apply_setting(i),
        View::Favourites => {
            let fi = a.fav_rows.get(i).copied().unwrap_or(i);
            a.fav_sel = if a.fav_sel == Some(fi) { None } else { Some(fi) };
        }
        _ => {}
    }
}

fn page_button(a: &mut App, hwnd: HWND, id: u16, w: i32) {
    if id >= CMD_QUIZ_ANSWER && id < CMD_QUIZ_ANSWER + 4 {
        let pick = (id - CMD_QUIZ_ANSWER) as usize;
        if a.quiz.picked.is_none() && pick < a.quiz.opts.len() {
            a.quiz.picked = Some(pick);
            a.quiz.asked += 1;
            if pick == a.quiz.answer {
                a.quiz.score += 1;
            }
        }
        return;
    }
    match id {
        CMD_QUIZ_NEXT => a.new_question(),
        CMD_FAV_OPEN | CMD_FAV_LOOKUP => {
            if let Some(i) = a.fav_sel {
                if let Some(f) = a.favs.get(i).cloned() {
                    a.query = f.word.clone();
                    a.view = View::Search;
                    unsafe {
                        let q = crate::ui::wide(&a.query);
                        SetWindowTextW(a.edit, PCWSTR(q.as_ptr()));
                        SetFocus(a.edit);
                    }
                    a.run_search(w);
                }
            }
        }
        CMD_FAV_DELETE => {
            if let Some(i) = a.fav_sel {
                if i < a.favs.len() {
                    let gone = a.favs.remove(i);
                    store::save_favs(&a.dir, &a.favs);
                    a.fav_sel = None;
                    a.status = format!("deleted {}", gone.word);
                }
            }
        }
        CMD_FAV_FILTER => {
            a.fav_filter = (a.fav_filter + 1) % 3;
        }
        _ => do_command(a, hwnd, id, w),
    }
}

fn do_command(a: &mut App, hwnd: HWND, id: u16, w: i32) {
    match id {
        CMD_NEW_TAB => a.new_tab(w),
        CMD_CLOSE_TAB => a.close_tab(w),
        CMD_EXIT => {
            unsafe {
                DestroyWindow(hwnd);
            }
        }
        CMD_CLEAR_BOX => {
            a.query.clear();
            unsafe {
                SetWindowTextW(a.edit, w!(""));
            }
            a.welcome_page(w);
        }
        CMD_CLEAR_HISTORY => {
            let hp = store::history_path(&a.dir);
            let _ = std::fs::write(&hp, "");
            a.open_history(w);
        }
        CMD_PAGE_SEARCH => {
            a.view = View::Search;
            if a.query.is_empty() {
                a.welcome_page(w);
            } else {
                a.run_search(w);
            }
        }
        CMD_PAGE_HISTORY => a.open_history(w),
        CMD_ADD_FOLDER => {
            if let Some(folder) = pick_folder(hwnd) {
                add_extra(&folder);
                a.reindex();
            }
        }
        CMD_ADD_FILES => {
            let picks = pick_files(hwnd);
            if !picks.is_empty() {
                for f in picks.iter() {
                    add_extra(f);
                }
                a.reindex();
            }
        }
        CMD_RELOAD_DICTS => {
            let _ = std::fs::remove_file(a.index_path());
            a.reindex();
        }
        CMD_OPEN_DICT_DIR => {
            let mut opened = false;
            if let Some(appdata) = appdata_dir() {
                let d = appdata.join("HoverDict").join("dicts");
                let _ = std::fs::create_dir_all(&d);
                opened = open_folder(&d);
            }
            if !opened {
                a.status = "the dictionaries folder could not be opened".into();
            }
        }
        CMD_COPY_WORD => {
            if let Some(e) = a.entry.clone() {
                let _ = e;
                a.status = "copying to the clipboard is not built yet".into();
            }
        }
        CMD_COPY_DEF => {
            if let Some(e) = a.entry.clone() {
                let mut out = String::new();
                for (i, s) in e.senses.iter().enumerate() {
                    out.push_str(&format!("{}. {}\n", i + 1, s.text));
                }
                let _ = out;
                a.status = "copying to the clipboard is not built yet".into();
            }
        }
        CMD_ABOUT => {
            let n = a.idx.as_ref().map(|i| i.n).unwrap_or(0);
            let body = format!(
                "HoverDict for Windows, Rust build {}\n\n{} entries indexed\n{} dictionary files\n\nWiktionary (Arabic and English) via kaikki.org, CC BY-SA 4.0; WordNet 3.0, Princeton licence; Tatoeba EN-AR, CC BY 2.0 FR; Arabic WordNet, CC BY-SA 3.0; CMUdict, BSD.",
                crate::VERSION,
                n,
                a.all_files().len()
            );
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "About HoverDict".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
            }
        }
        CMD_DIAG => {
            let body = format!(
                "index entries: {}\ndictionary files: {}\nindex open: {:.2} ms\nsearch + layout: {:.2} ms\npaint: {:.2} ms\nlaunch to ready: {:.0} ms",
                a.idx.as_ref().map(|i| i.n).unwrap_or(0),
                a.all_files().len(),
                a.t_open,
                a.t_search,
                a.t_paint,
                a.t_ready
            );
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "Diagnostics".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
            }
        }
        CMD_PAGE_FAV => {
            a.view = View::Favourites;
        }
        CMD_PAGE_QUIZ => {
            if a.quiz.opts.is_empty() {
                a.new_question();
            }
            a.view = View::Quiz;
        }
        CMD_PAGE_DICTS => {
            a.dict_table();
            a.view = View::Dictionaries;
        }
        CMD_PAGE_SETTINGS => {
            a.view = View::Settings;
        }
        CMD_SAVE_WORD => {
            a.save_current();
        }
        CMD_BIGGER => a.set_zoom(a.settings.zoom + 0.15, hwnd),
        CMD_SMALLER => a.set_zoom(a.settings.zoom - 0.15, hwnd),
        CMD_PIN_FOLDER => {
            if let Some(folder) = pick_folder(hwnd) {
                let path = folder.to_string_lossy().to_string();
                if !a.pins.iter().any(|x| x == &path) {
                    a.pins.push(path);
                }
                a.save_now();
            }
        }
        CMD_PIN_RECENT => {
            a.status = if a.pins.is_empty() {
                "Nothing yet".to_string()
            } else {
                format!("{} pinned folders on the bar", a.pins.len())
            };
        }
        CMD_REMOVE_DICT => {
            let sel = a.dict_sel.and_then(|i| a.dict_paths().get(i).cloned());
            match sel {
                Some(path) => {
                    let folder = path.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                    if remove_extra(&folder) {
                        a.dict_rows.clear();
                        a.dict_table();
                        a.status = format!("removed {}", folder);
                        a.reindex();
                    } else {
                        a.status = format!("{} is in a built-in folder: delete the file to remove it", path.to_string_lossy());
                    }
                }
                None => {
                    a.status = "pick a dictionary row first".to_string();
                }
            }
        }
        _ => {
            a.status = "that part of the program is not built yet".into();
        }
    }
}

// The menu bar. Items whose feature is not in the Rust build yet are greyed, so nothing
// on screen promises something that does not happen.
fn build_menu(hwnd: HWND) {
    unsafe {
        let file = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(file, MF_STRING, CMD_NEW_TAB as usize, w!("New tab\tCtrl+T"));
        let _ = AppendMenuW(file, MF_STRING, CMD_CLOSE_TAB as usize, w!("Close tab\tCtrl+W"));
        let _ = AppendMenuW(file, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(file, MF_STRING | MF_GRAYED, CMD_EXPORT_SAVED as usize, w!("Export saved words to CSV..."));
        let _ = AppendMenuW(file, MF_STRING | MF_GRAYED, CMD_IMPORT_LIST as usize, w!("Import a word list..."));
        let _ = AppendMenuW(file, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(file, MF_STRING, CMD_EXIT as usize, w!("Exit"));

        let edit = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(edit, MF_STRING | MF_GRAYED, CMD_COPY_WORD as usize, w!("Copy the word"));
        let _ = AppendMenuW(edit, MF_STRING | MF_GRAYED, CMD_COPY_DEF as usize, w!("Copy the definition"));
        let _ = AppendMenuW(edit, MF_STRING, CMD_CLEAR_BOX as usize, w!("Clear the search box"));
        let _ = AppendMenuW(edit, MF_STRING, CMD_CLEAR_HISTORY as usize, w!("Clear the lookup history"));

        let view = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(view, MF_STRING, CMD_VIEW_FULL as usize, w!("Full mode"));
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_VIEW_COMPACT as usize, w!("Compact mode\tCtrl+M"));
        let _ = AppendMenuW(view, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_THEME_DARK as usize, w!("Theme: Dark"));
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_THEME_LIGHT as usize, w!("Theme: Light"));
        let _ = AppendMenuW(view, MF_STRING | MF_GRAYED, CMD_THEME_VERBACE as usize, w!("Theme: Verbace-like"));
        let _ = AppendMenuW(view, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(view, MF_STRING, CMD_BIGGER as usize, w!("Bigger text"));
        let _ = AppendMenuW(view, MF_STRING, CMD_SMALLER as usize, w!("Smaller text"));

        let tools = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(tools, MF_STRING, CMD_DIAG as usize, w!("Diagnostics..."));
        let _ = AppendMenuW(tools, MF_STRING | MF_GRAYED, CMD_PAUSE_HOVER as usize, w!("Pause hover for 30 minutes"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_OPEN_DICT_DIR as usize, w!("Open the dictionaries folder"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_RELOAD_DICTS as usize, w!("Reload dictionaries"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_ADD_FOLDER as usize, w!("Add a dictionary folder..."));
        let _ = AppendMenuW(tools, MF_STRING, CMD_ADD_FILES as usize, w!("Add dictionary files..."));
        let _ = AppendMenuW(tools, MF_STRING | MF_GRAYED, CMD_PACKS as usize, w!("Dictionary packs..."));

        let help = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(help, MF_STRING, CMD_ABOUT as usize, w!("About HoverDict"));
        let _ = AppendMenuW(help, MF_STRING | MF_GRAYED, CMD_SHORTCUTS as usize, w!("Keyboard shortcuts"));

        let bar = CreateMenu().unwrap_or_default();
        let _ = AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("File"));
        let _ = AppendMenuW(bar, MF_POPUP, edit.0 as usize, w!("Edit"));
        let _ = AppendMenuW(bar, MF_POPUP, view.0 as usize, w!("View"));
        let _ = AppendMenuW(bar, MF_POPUP, tools.0 as usize, w!("Tools"));
        let _ = AppendMenuW(bar, MF_POPUP, help.0 as usize, w!("Help"));
        SetMenu(hwnd, bar);
    }
}

// ---- where dictionaries live, and how he points at them ----
#[cfg(windows)]
pub mod dictpaths {
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS,
    BROWSEINFOW,
};

pub fn appdata_dir() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(PathBuf::from)
}

pub fn profile_dir() -> Option<PathBuf> {
    std::env::var("USERPROFILE").ok().map(PathBuf::from)
}

pub fn is_dict_ext(p: &std::path::Path) -> bool {
    matches!(
        p.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref(),
        Some("mdx") | Some("ifo") | Some("dsl") | Some("dz") | Some("xdxf") | Some("tsv")
    )
}

// The folders he added himself, kept in our own file so the .NET app's settings.json
// is never rewritten behind its back.
pub fn extra_list_path() -> Option<PathBuf> {
    appdata_dir().map(|a| a.join("HoverDict").join("rust-dicts.txt"))
}

pub fn read_extra() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = extra_list_path() {
        if let Ok(t) = std::fs::read_to_string(&p) {
            for line in t.lines() {
                let s = line.trim().trim_start_matches('\u{feff}');
                if !s.is_empty() {
                    v.push(PathBuf::from(s));
                }
            }
        }
    }
    v
}

pub fn add_extra(p: &std::path::Path) {
    if let Some(f) = extra_list_path() {
        if let Some(parent) = f.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut t = std::fs::read_to_string(&f).unwrap_or_default();
        let s = p.to_string_lossy().to_string();
        if !t.lines().any(|l| l.trim().eq_ignore_ascii_case(&s)) {
            if !t.is_empty() && !t.ends_with('\n') {
                t.push('\n');
            }
            t.push_str(&s);
            t.push('\n');
            let _ = std::fs::write(&f, t);
        }
    }
}

// Reads a JSON array of strings under a key, escapes and all, so a Windows path written
// as "C:\\Dicts" comes back as C:\Dicts instead of being dropped.
pub fn json_strings_after(text: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let text = text.trim_start_matches('\u{feff}');
    let k = format!("\"{}\"", key);
    let i = match text.find(&k) {
        Some(i) => i + k.len(),
        None => return out,
    };
    let rest = &text[i..];
    let bytes = rest.as_bytes();
    let a = match rest.find('[') {
        Some(a) => a,
        None => return out,
    };
    let mut j = a + 1;
    while j < bytes.len() {
        match bytes[j] as char {
            ']' => break,
            '"' => {
                let mut s = String::new();
                j += 1;
                while j < bytes.len() {
                    let ch = bytes[j] as char;
                    if ch == '\\' {
                        j += 1;
                        if j >= bytes.len() {
                            break;
                        }
                        match bytes[j] as char {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            'u' => {
                                let end = (j + 5).min(bytes.len());
                                let hex = String::from_utf8_lossy(&bytes[j + 1..end]).to_string();
                                if let Ok(code) = u32::from_str_radix(hex.trim(), 16) {
                                    if let Some(c) = char::from_u32(code) {
                                        s.push(c);
                                    }
                                }
                                j += 4;
                            }
                            other => s.push(other),
                        }
                    } else if ch == '"' {
                        break;
                    } else {
                        s.push(ch);
                    }
                    j += 1;
                }
                out.push(s);
            }
            _ => {}
        }
        j += 1;
    }
    out
}

// Walk the user profile for dictionary files, skipping the folders that would make this
// take minutes. Used only when nothing was found where the app expects dictionaries.
pub fn scan_profile() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(root) = profile_dir() {
        scan_walk(&root, 0, &mut out, 64);
    }
    out
}

fn scan_walk(d: &std::path::Path, depth: u32, out: &mut Vec<PathBuf>, budget: usize) {
    if depth > 4 || out.len() >= budget {
        return;
    }
    let name = d.file_name().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    if matches!(name.as_str(), "appdata" | "node_modules" | ".git" | "windows" | "temp" | "cache") {
        return;
    }
    let rd = match std::fs::read_dir(d) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            scan_walk(&p, depth + 1, out, budget);
        } else if is_dict_ext(&p) {
            out.push(p);
        }
        if out.len() >= budget {
            return;
        }
    }
}

pub fn pick_files(owner: HWND) -> Vec<PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 65536];
        let filter: Vec<u16> = "Dictionary files\0*.mdx;*.ifo;*.dsl;*.dz;*.tsv\0All files\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title: Vec<u16> = "Add dictionary files".encode_utf16().chain(std::iter::once(0)).collect();
        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = PCWSTR(filter.as_ptr());
        ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = PCWSTR(title.as_ptr());
        ofn.Flags = OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        if !GetOpenFileNameW(&mut ofn).as_bool() {
            return Vec::new();
        }
        let mut parts: Vec<String> = Vec::new();
        let mut i = 0;
        while i < buf.len() {
            let start = i;
            while i < buf.len() && buf[i] != 0 {
                i += 1;
            }
            if i == start {
                break;
            }
            parts.push(String::from_utf16_lossy(&buf[start..i]));
            i += 1;
        }
        let mut out = Vec::new();
        if parts.len() == 1 {
            out.push(PathBuf::from(&parts[0]));
        } else if parts.len() > 1 {
            let dir = PathBuf::from(&parts[0]);
            for n in parts.iter().skip(1) {
                out.push(dir.join(n));
            }
        }
        out
    }
}

pub fn open_folder(p: &std::path::Path) -> bool {
    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let path: Vec<u16> = p.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let r = windows::Win32::UI::Shell::ShellExecuteW(
            HWND(std::ptr::null_mut()),
            PCWSTR(op.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        r.0 as usize > 32
    }
}

pub fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let mut name = vec![0u16; 1024];
        let title: Vec<u16> = "Add a dictionary folder".encode_utf16().chain(std::iter::once(0)).collect();
        let mut bi = BROWSEINFOW::default();
        bi.hwndOwner = owner;
        bi.pszDisplayName = PWSTR(name.as_mut_ptr());
        bi.lpszTitle = PCWSTR(title.as_ptr());
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut path = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut path).as_bool();
        CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
        if !ok {
            return None;
        }
        let s: String = String::from_utf16_lossy(&path).trim_end_matches('\u{0}').to_string();
        if s.is_empty() {
            None
        } else {
            Some(PathBuf::from(s))
        }
    }
}
}


// ---- the self test: the exe runs itself the way a person would, and photographs itself ----

fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// The window's own pixels, off its own device context.
fn shot_window(hwnd: HWND, path: &std::path::Path) -> bool {
    unsafe {
        let mut rc = RECT::default();
        if GetClientRect(hwnd, &mut rc).is_err() {
            return false;
        }
        let (w, h) = (rc.right, rc.bottom);
        if w <= 0 || h <= 0 {
            return false;
        }
        let sf = match Surface::new(w, h) {
            Some(x) => x,
            None => return false,
        };
        let src = GetDC(hwnd);
        let ok = BitBlt(sf.dc, 0, 0, w, h, src, 0, 0, SRCCOPY).is_ok();
        ReleaseDC(hwnd, src);
        ok && sf.save(&path.to_string_lossy()).is_ok()
    }
}

fn post_hover(hwnd: HWND, word: &str) {
    let b = word.as_bytes().to_vec().into_boxed_slice();
    let n = b.len();
    let ptr = Box::into_raw(b) as *mut u8;
    unsafe {
        let _ = PostMessageW(hwnd, WM_HOVER, WPARAM(n), LPARAM(ptr as isize));
    }
    pump();
}

// A drop the way Explorer makes one: the same message, the same list of paths.
fn synth_drop(hwnd: HWND, paths: &[String]) -> bool {
    unsafe {
        let mut names: Vec<u16> = Vec::new();
        for p in paths {
            for u in p.encode_utf16() {
                names.push(u);
            }
            names.push(0);
        }
        names.push(0);
        let size = 20 + names.len() * 2;
        let h = match windows::Win32::System::Memory::GlobalAlloc(
            windows::Win32::System::Memory::GMEM_MOVEABLE | windows::Win32::System::Memory::GMEM_ZEROINIT,
            size,
        ) {
            Ok(h) => h,
            Err(_) => return false,
        };
        if h.0.is_null() {
            return false;
        }
        let base = windows::Win32::System::Memory::GlobalLock(h) as *mut u8;
        if base.is_null() {
            return false;
        }
        std::ptr::write_unaligned(base as *mut u32, 20);
        std::ptr::write_unaligned(base.add(16) as *mut i32, 1);
        let dst = base.add(20) as *mut u16;
        std::ptr::copy_nonoverlapping(names.as_ptr(), dst, names.len());
        let _ = windows::Win32::System::Memory::GlobalUnlock(h);
        let _ = PostMessageW(hwnd, WM_DROPFILES, WPARAM(h.0 as usize), LPARAM(0));
    }
    true
}

fn selftest(hwnd: HWND, out: &std::path::Path) -> i32 {
    let a = unsafe { app() };
    let mut lines: Vec<String> = Vec::new();
    let mut fails = 0;
    let _ = std::fs::create_dir_all(out);
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
    }
    let (w, h) = (rc.right, rc.bottom);
    // The exe has no console, so a panic has to be written down somewhere.
    let pan = out.join("selftest-panic.txt");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&pan, format!("{}\n", info));
    }));

    // 1: it launched
    let entries = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    lines.push(format!(
        "1 launch: window {}x{}, index {} entries, ready {:.0} ms",
        w, h, entries, a.t_ready
    ));
    if entries == 0 {
        fails += 1;
        lines.push("   FAIL the index is empty".into());
    }

    // 2: a search, the way typing does it
    a.query = "car".to_string();
    unsafe {
        SetWindowTextW(a.edit, w!("car"));
    }
    a.run_search(w);
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    lines.push(format!(
        "2 search car: {} matches, page {} blocks, height {}",
        a.hits.len(),
        a.page.len(),
        a.page_h
    ));
    if a.entry.is_none() {
        fails += 1;
        lines.push("   FAIL no entry for the word".into());
    }
    let shot = out.join("selftest-search.png");
    lines.push(format!("   picture {} {}", shot.display(), shot_window(hwnd, &shot)));

    // 3: every page
    let mut page_report: Vec<String> = Vec::new();
    a.dict_table();
    page_report.push(format!("Dictionaries {} rows", a.dict_rows.len()));
    a.view = View::Dictionaries;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    let shot = out.join("selftest-dictionaries.png");
    let _ = shot_window(hwnd, &shot);
    a.view = View::Settings;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    page_report.push(format!("Settings {} rows", a.settings_rows().len()));
    let shot = out.join("selftest-settings.png");
    let _ = shot_window(hwnd, &shot);
    a.view = View::Favourites;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    page_report.push(format!("Favourites {} rows", a.favs.len()));
    let shot = out.join("selftest-favourites.png");
    let _ = shot_window(hwnd, &shot);
    a.new_question();
    a.view = View::Quiz;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    page_report.push(format!("Quiz {} choices", a.quiz.opts.len()));
    let shot = out.join("selftest-quiz.png");
    let _ = shot_window(hwnd, &shot);
    lines.push(format!("3 pages: {}", page_report.join(", ")));
    a.view = View::Search;
    a.run_search(w);
    pump();

    // 4: tabs
    let before = a.tabs.len();
    a.new_tab(w);
    a.query = "book".to_string();
    a.run_search(w);
    pump();
    lines.push(format!(
        "4 tabs: {} then {}, titles {:?}",
        before,
        a.tabs.len(),
        a.tabs.iter().map(|t| t.title.clone()).collect::<Vec<String>>()
    ));
    if a.tabs.len() != before + 1 {
        fails += 1;
        lines.push("   FAIL the tab did not open".into());
    }
    a.close_tab(w);
    pump();

    // 5: zoom, and the value it leaves behind
    a.query = "car".to_string();
    a.run_search(w);
    pump();
    let h100 = a.page_h;
    a.set_zoom(1.15, hwnd);
    pump();
    let h115 = a.page_h;
    a.set_zoom(0.85, hwnd);
    pump();
    let h85 = a.page_h;
    a.set_zoom(1.0, hwnd);
    pump();
    lines.push(format!(
        "5 zoom: page height {} at 1.00, {} at 1.15, {} at 0.85, saved zoom {}",
        h100, h115, h85, a.settings.zoom
    ));
    if !(h115 > h100 && h85 < h100) {
        fails += 1;
        lines.push("   FAIL the zoom did not change the page".into());
    }

    // 6: a dictionary dropped on the window, read where it sits
    let fixture = out.join("selftest-drop.tsv");
    let _ = std::fs::write(&fixture, "hoverprobe\tn.\ta word dropped on the window\n");
    let before = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    let files_before = a.all_files().len();
    let mut found = false;
    let drop_ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    if synth_drop(hwnd, &[fixture.to_string_lossy().to_string()]) {
        pump();
        for _ in 0..80 {
            pump();
            found = a.idx.as_ref().and_then(|i| i.exact("hoverprobe")).is_some();
            if found {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    }));
    let after = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    let built = BUILD.lock().ok().and_then(|g| g.map(|(e, f, ms)| (e, f, ms)));
    let registered = extra_list_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| t.contains("selftest-drop.tsv"))
        .unwrap_or(false);
    lines.push(format!(
        "6 drop: files seen {} -> {}, entries {} -> {}, word found {}, registered in place {}, status: {}",
        files_before, a.all_files().len(), before, after, found, registered, a.status
    ));
    lines.push(format!("   rebuild reported {:?}", built));
    if !registered || !found {
        fails += 1;
        lines.push("   FAIL the dropped file was not taken".into());
    }

    // 7: a hover over real text in a real window, read off the screen
    a.settings.hover = true;
    a.hover_on = true;
    a.hover_busy = false;
    a.last_hover.clear();
    a.settings.dwell_ms = 150;
    a.probe = Some((120, 540, "car".to_string()));
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    let mut wr = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut wr);
        SetCursorPos(wr.left + 160, wr.top + 34 + 560);
    }
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, w, h, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = UpdateWindow(hwnd);
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    let mut shown = false;
    let hover_ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    for _ in 0..80 {
        // Keep the dwell anchored on the pointer, so the "moved away" rule never fires
        // while the test waits for the word.
        let (cx, cy) = crate::hover::cursor();
        a.dwell_pt = (cx, cy);
        if a.dwell_start == 0 {
            a.dwell_start = crate::hover::now_ms() - 500;
        }
        a.hover_busy = false;
        hover_tick();
        pump();
        if a.show_popup {
            shown = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    }));
    lines.push(format!("   drop step completed {}, hover step completed {}", drop_ok.is_ok(), hover_ok.is_ok()));
    let last = crate::ocr::LAST.lock().ok().and_then(|g| {
        g.as_ref().map(|r| format!("{:?} grab {:.1} prep {:.1} read {:.1}", r.text, r.ms_grab, r.ms_prep, r.ms_ocr))
    });
    let ocrlog: Vec<String> = crate::hover::OCRLOG.lock().map(|g| g.clone()).unwrap_or_default();
    lines.push(format!(
        "7 hover: popup {} at {}, word {:?}, reader {:?}",
        shown, a.show_popup, a.popup_word, last
    ));
    for l in ocrlog.iter().take(6) {
        lines.push(format!("   stage: {}", l));
    }
    if shown {
        let shot = out.join("selftest-hover.png");
        let ok = if a.popup.is_invalid() { false } else { shot_window(a.popup, &shot) };
        lines.push(format!("   picture {} {}", shot.display(), ok));
    } else {
        fails += 1;
        lines.push("   FAIL no popup appeared".into());
    }

    // 8: the three panel modes, each photographed
    let word = if a.popup_word.is_empty() { "car".to_string() } else { a.popup_word.clone() };
    for mode in 0..3u8 {
        a.settings.panel = mode;
        unsafe {
            ShowWindow(a.popup, SW_HIDE);
        }
        a.show_popup = false;
        a.last_hover.clear();
        a.build_popup(&word);
        if a.popup.is_invalid() {
            a.popup = unsafe { make_popup(a.hwnd) };
        }
        let pw = a.popup_w;
        let ph = a.popup_h;
        let mut wr = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd, &mut wr);
            SetWindowPos(a.popup, HWND_TOPMOST, wr.left + 470, wr.top + 300, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(a.popup, None, true);
            let _ = UpdateWindow(a.popup);
        }
        a.popup_rect = RECT { left: wr.left + 470, top: wr.top + 300, right: wr.left + 470 + pw, bottom: wr.top + 300 + ph };
        a.show_popup = true;
        std::thread::sleep(std::time::Duration::from_millis(250));
        lines.push(format!("   panel {}: flag {} popup visible {}", mode, a.show_popup, unsafe { IsWindowVisible(a.popup).as_bool() }));
        pump();
        let shot = out.join(format!("selftest-panel{}.png", mode));
        let ok = if a.popup.is_invalid() { false } else { shot_window(a.popup, &shot) };
        lines.push(format!(
            "8 panel {}: popup {}x{}, shown {}, picture {} {}",
            mode, a.popup_w, a.popup_h, a.show_popup, shot.display(), ok
        ));
        if !ok {
            fails += 1;
        }
    }
    a.probe = None;
    a.settings.panel = 0;

    lines.push(format!("selftest exit {}", if fails == 0 { 0 } else { 1 }));
    let report = out.join("selftest.txt");
    let _ = std::fs::write(&report, lines.join("\n") + "\n");
    for l in lines.iter() {
        println!("{}", l);
    }
    if fails == 0 {
        0
    } else {
        1
    }
}

pub fn run(args: Vec<String>) {
    crate::ocr::start();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let phase = arg(&args, "--phase").unwrap_or_else(|| "all".into());
    let shot = arg(&args, "--screenshot");
    let dump = arg(&args, "--ui-dump");

    let mut a = Box::new(App::new(dir));
    // A dictionary file given straight to the check: build its index in place.
    if let Ok(f) = std::env::var("HOVERDICT_MDX") {
        let files = vec![PathBuf::from(f)];
        let out = a.index_path();
        let t0 = std::time::Instant::now();
        let r = build_index(&files, &out);
        a.t_build = t0.elapsed().as_secs_f64() * 1000.0;
        a.note(&format!("check index: entries {} in {:.0} ms", r.entries, a.t_build));
        for e in r.errors.iter() {
            a.note(&format!("dict error: {}", e));
        }
    }
    if phase == "startup" && std::env::var("HOVERDICT_COLD").is_ok() {
        let _ = std::fs::remove_file(a.index_path());
    }
    // The index is the whole speed story: open it straight from disk. On a true
    // first run there is nothing to open yet, so the window comes up first and the
    // build runs on a worker thread instead of holding the launch.
    if !a.open_index() {
        if shot.is_some() {
            a.rebuild_index();
        } else {
            a.building = true;
            a.status = "first run: building the index from the dictionary files, once".into();
        }
    }
    a.t_ready = since_launch_ms();
    unsafe {
        APP = &mut *a;
    }

    if let Some(shot_path) = shot {
        run_phase(&phase, &shot_path, dump.as_deref());
        return;
    }

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(DARK.bg),
            lpszClassName: w!("HoverDictRust"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let pc = WNDCLASSW {
            lpfnWndProc: Some(popup_proc),
            hInstance: hinst.into(),
            lpszClassName: w!("HoverDictPopup"),
            ..Default::default()
        };
        RegisterClassW(&pc);
        let app = app();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("HoverDictRust"),
            w!("HoverDict"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            app.settings.width,
            app.settings.height,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.is_invalid() {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        // Files and folders can be dropped on the window: they are read where they sit.
        windows::Win32::UI::Shell::DragAcceptFiles(hwnd, true);
        // The self test drives this same window and photographs it.
        if let Some(dir) = arg(&args, "--selftest") {
            let code = selftest(hwnd, std::path::Path::new(&dir));
            std::process::exit(code);
        }
        app.t_ready = since_launch_ms();
        if app.building {
            let files = app.all_files();
            let out = app.index_path();
            let h = hwnd.0 as usize;
            std::thread::spawn(move || {
                let t0 = std::time::Instant::now();
                let r = build_index(&files, &out);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if let Ok(mut g) = BUILD.lock() {
                    *g = Some((r.entries, r.files, ms));
                }
                unsafe {
                    let _ = PostMessageW(HWND(h as *mut _), WM_INDEXED, WPARAM(0), LPARAM(0));
                }
            });
        }
        // Warm the text path (font loading, Arabic shaping) off the message loop, so
        // the first keystroke after launch costs the same as every one after it.
        std::thread::spawn(|| unsafe {
            if let Some(s) = Surface::new(360, 140) {
                let mut p = Painter::new(s.dc);
                let t = &DARK;
                let en = Run {
                    s: "a road vehicle with four wheels".into(),
                    pt: 11.5,
                    weight: 400,
                    italic: false,
                    color: t.text,
                };
                let ar = Run {
                    s: "\u{0633}\u{064A}\u{0627}\u{0631}\u{0629}: \u{0645}\u{0631}\u{0643}\u{0628}\u{0629}".into(),
                    pt: 14.0,
                    weight: 400,
                    italic: false,
                    color: t.trans,
                };
                p.para(&en, 0, 0, 320, false);
                p.para(&ar, 0, 24, 320, true);
                p.row(&[en.clone()], 0, 48, 10);
                // The same shapes the popup and the page measure, so the first
                // measurement in a session costs what every later one costs.
                let v: Vec<Para> = vec![
                    Para { runs: vec![en.clone()], indent: 0, gap: 2, rtl: false, kind: Kind::Para },
                    Para { runs: vec![ar.clone()], indent: 26, gap: 2, rtl: true, kind: Kind::Para },
                ];
                for it in v.iter() {
                    for r in it.runs.iter() {
                        p.measure_para(r, 380, it.rtl);
                    }
                }
            }
        });
        SetTimer(hwnd, 1, 60, None);
        crate::hover::start();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn render(app: &mut App, w: i32, h: i32, path: &str) {
    if let Some(s) = Surface::new(w, h) {
        app.offscreen = true;
        app.paint(s.dc, w, h);
        app.offscreen = false;
        if let Err(e) = s.save(path) {
            app.note(&format!("png: {}", e));
        }
    }
}

fn run_phase(phase: &str, shot: &str, dump: Option<&str>) {
    if let Some(d) = dump {
        let _ = std::fs::write(d, format!("phase {} started\n", phase));
    }
    unsafe {
        let a = app();
        let word = std::env::var("HOVERDICT_WORD").unwrap_or_else(|_| "car".to_string());
        let w = 980;
        let h = 760;
        match phase {
            "chrome" => {
                a.query.clear();
                a.run_search(w);
                a.note(&format!("chrome: welcome blocks {} height {}", a.page.len(), a.page_h));
                if let Some(d) = dump {
                    a.dump(d);
                }
                a.note("chrome: dumped before render");
                render(a, w, h, shot);
                a.note("chrome: rendered");
            }
            "menu" => {
                a.query = word.clone();
                a.run_search(w);
                a.menu_open = Some(3);
                render(a, w, h, shot);
                a.menu_open = None;
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "tabs" => {
                a.query = word.clone();
                a.run_search(w);
                a.new_tab(w);
                a.query = "harbourlight".to_string();
                a.run_search(w);
                a.new_tab(w);
                a.query = "car".to_string();
                a.run_search(w);
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "dictpage" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "dictpage"));
                }
                a.dict_table();
                a.view = View::Dictionaries;
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "settings" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "settings"));
                }
                a.view = View::Settings;
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "favs" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "favs"));
                }
                for word in ["car", "carburetor", "harbourlight", "lantern", "quay"] {
                    a.query = word.to_string();
                    a.run_search(w);
                    a.save_current();
                }
                a.view = View::Favourites;
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "quiz" => {
                if let Some(d) = dump {
                    let _ = std::fs::write(d, format!("phase {} started\n", "quiz"));
                }
                for word in ["car", "carburetor", "harbourlight", "lantern", "quay"] {
                    a.query = word.to_string();
                    a.run_search(w);
                    a.save_current();
                }
                a.view = View::Quiz;
                a.new_question();
                for k in 0..4 {
                    a.note(&format!("quiz {}: answer at position {} of 4", k + 1, a.quiz.answer + 1));
                    a.new_question();
                }
                let wrong = if a.quiz.answer == 0 { 1 } else { 0 };
                a.quiz.picked = Some(wrong);
                a.quiz.asked += 1;
                if wrong == a.quiz.answer {
                    a.quiz.score += 1;
                }
                a.note(&format!("quiz picture: picked {} where the answer was {}", wrong + 1, a.quiz.answer + 1));
                render(a, w, h, shot);
                if let Some(d) = dump {
                    a.dump(d);
                }
            }
            "results" | "design" | "pages" | "mdx" => {
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
            "narrow" => {
                a.query = word.clone();
                a.run_search(520);
                render(a, 520, 720, shot);
            }
            "popup" => {
                a.build_popup(&word);
                let mut s = Surface::new(a.popup_w, a.popup_h).unwrap();
                a.paint_popup(s.dc, 0, 0, a.popup_w, a.popup_h);
                let _ = s.save(shot);
            }
            "hoverlive" => {
                a.query = word.clone();
                a.run_search(w);
                let t0 = std::time::Instant::now();
                a.build_popup(&word);
                a.popup_rect = RECT { left: 470, top: 300, right: 470 + a.popup_w, bottom: 300 + a.popup_h };
                a.show_popup = true;
                render(a, w, h, shot);
                a.show_popup = false;
                a.note(&format!("hoverlive: dwell end to popup filled {:.2} ms", t0.elapsed().as_secs_f64() * 1000.0));
            }
            "hoverocr" => {
                a.query = word.clone();
                a.run_search(w);
                a.probe = Some((120, 552, "HoverDict".to_string()));
                a.build_popup(&word);
                a.popup_rect = RECT { left: 470, top: 300, right: 470 + a.popup_w, bottom: 300 + a.popup_h };
                a.show_popup = true;
                if let Some(sf) = Surface::new(w, h) {
                    a.offscreen = true;
                    a.paint(sf.dc, w, h);
                    a.offscreen = false;
                    let _ = sf.save(shot);
                    // The reader runs on the very pixels this build drew, so the word it
                    // returns can be checked against the word on the page.
                    for round in 0..2 {
                        let r = crate::ocr::read_pixels(sf.pixels(), w, h, 200, 572, 0, 0, a.popup_rect, &["en-US", "ar"]);
                        a.note(&format!(
                            "hoverocr: read {} on our own pixels: prep {:.1} ms, read {:.1} ms, total {:.1} ms, word {:?}",
                            round + 1,
                            r.ms_prep,
                            r.ms_ocr,
                            r.ms_prep + r.ms_ocr,
                            r.text
                        ));
                        if round == 0 {
                            for l in r.log.iter() {
                                a.note(l);
                            }
                        }
                    }
                }
                a.show_popup = false;
                a.probe = None;
                // The live path: a job to the reader thread that holds the engines.
                crate::ocr::request(a.hwnd.0 as isize, 200, 572, a.popup_rect, &["en-US".to_string(), "ar".to_string()]);
                for _ in 0..80 {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    if let Ok(last) = crate::ocr::LAST.lock() {
                        if let Some(r) = last.as_ref() {
                            a.note(&format!(
                                "hoverocr: reader thread on the live path: grab {:.1} ms, prep {:.1} ms, read {:.1} ms, word {:?}",
                                r.ms_grab, r.ms_prep, r.ms_ocr, r.text
                            ));
                            break;
                        }
                    }
                }
                // And the grab stage off the real desktop.
                let g = crate::ocr::word_at(150, 316, RECT::default(), &["en-US", "ar"]);
                a.note(&format!(
                    "hoverocr: screen grab {:.1} ms, prep {:.1} ms, read {:.1} ms, text {:?}",
                    g.ms_grab, g.ms_prep, g.ms_ocr, g.text
                ));
                a.note(&format!("hoverocr: panel mode {} of 3 (auto, click, pin)", a.settings.panel));
            }
            "hovermode" => {
                let mode: usize = std::env::var("HOVERDICT_PANEL").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                a.settings.panel = mode as u8;
                a.query = word.clone();
                a.run_search(w);
                a.build_popup(&word);
                a.popup_rect = RECT { left: 470, top: 300, right: 470 + a.popup_w, bottom: 300 + a.popup_h };
                a.show_popup = true;
                a.status = match mode {
                    1 => "panel: click - stays until a click elsewhere".to_string(),
                    2 => "panel: pin - stays until Esc".to_string(),
                    _ => "panel: auto - hides when the mouse moves away".to_string(),
                };
                a.note(&format!(
                    "hovermode {}: popup {}x{}, {}",
                    mode, a.popup_w, a.popup_h, a.status
                ));
                render(a, w, h, shot);
                a.show_popup = false;
            }
            "startup" => {
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
            "perf" => {
                for q in ["c", "ca", "car", "carburetor"] {
                    a.query = q.to_string();
                    a.run_search(w);
                    let mut s = Surface::new(w, h).unwrap();
                    a.offscreen = true;
                    a.paint(s.dc, w, h);
                    a.offscreen = false;
                    a.note(&format!(
                        "perf: '{}' search+layout {:.2} ms, paint {:.2} ms",
                        q, a.t_search, a.t_paint
                    ));
                }
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
            "history" => {
                for q in ["car", "carburetor", "road", "engine"] {
                    a.query = q.to_string();
                    a.run_search(w);
                }
                let _ = store::set_state("car", "tolearn");
                a.open_history(w);
                render(a, w, h, shot);
            }
            _ => {
                a.query = word.clone();
                a.run_search(w);
                render(a, w, h, shot);
            }
        }
        if let Some(d) = dump {
            a.dump(d);
        }
    }
}
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const VERSION: &str = "0.1.0";

// Every dictionary file in the folders next to the exe (and its dicts subfolder).
pub fn dict_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        collect(d, &mut out, 0);
    }
    out.sort();
    // The same file reached through two folders is one dictionary: key on the resolved path.
    let mut seen: Vec<String> = Vec::new();
    let mut uniq: Vec<PathBuf> = Vec::new();
    for p in out {
        let key = std::fs::canonicalize(&p)
            .map(|c| c.to_string_lossy().to_lowercase())
            .unwrap_or_else(|_| p.to_string_lossy().to_lowercase());
        if seen.iter().any(|k| k == &key) {
            continue;
        }
        seen.push(key);
        uniq.push(p);
    }
    uniq
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 3 {
        return;
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out, depth + 1);
            continue;
        }
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext == "mdx" {
            out.push(p);
        }
    }
}

pub struct BuildReport {
    pub entries: usize,
    pub files: usize,
    pub bytes: u64,
    pub ms: u128,
    pub errors: Vec<String>,
    pub titles: Vec<String>,
}

pub fn build_index(files: &[PathBuf], out: &Path) -> BuildReport {
    let t0 = Instant::now();
    let mut map: HashMap<String, Vec<model::Entry>> = HashMap::new();
    let mut errors = Vec::new();
    let mut titles = Vec::new();
    for f in files {
        match mdx::load_into(&mut map, &f.to_string_lossy()) {
            Ok((title, _n)) => titles.push(title),
            Err(e) => errors.push(format!("{}: {}", f.file_name().unwrap_or_default().to_string_lossy(), e)),
        }
    }
    let mut items: Vec<(String, model::Entry)> = Vec::with_capacity(map.len());
    for (k, mut v) in map.into_iter() {
        if v.len() == 1 {
            items.push((k, v.remove(0)));
        } else if let Some(first) = v.into_iter().next() {
            items.push((k, first));
        }
    }
    let entries = items.len();
    let bytes = index::build(out, items).unwrap_or(0);
    BuildReport { entries, files: files.len(), bytes, ms: t0.elapsed().as_millis(), errors, titles }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Headless paths: used by the build check and by the self test on any platform.
    if let Some(pos) = args.iter().position(|a| a == "--build-index") {
        let out = PathBuf::from(args.get(pos + 1).cloned().unwrap_or_default());
        let dirs: Vec<PathBuf> = args[pos + 2..].iter().map(PathBuf::from).collect();
        let files = dict_files(&dirs);
        let r = build_index(&files, &out);
        println!("files {} entries {} bytes {} ms {}", r.files, r.entries, r.bytes, r.ms);
        for t in r.titles {
            println!("dict: {}", t);
        }
        for e in r.errors {
            println!("error: {}", e);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--lookup") {
        let idx_path = PathBuf::from(args.get(pos + 1).cloned().unwrap_or_default());
        let word = args.get(pos + 2).cloned().unwrap_or_default();
        let idx = index::Index::open(&idx_path).expect("index");
        println!("count {}", idx.count());
        if let Some(e) = idx.exact(&word) {
            print_entry(&e);
        }
        for (head, e) in idx.prefix(&word, 6) {
            println!("prefix: {} -> {} senses", head, e.senses.len());
        }
        return;
    }

    #[cfg(windows)]
    {
        app::run(args);
        return;
    }

    #[cfg(not(windows))]
    {
        println!("HoverDict {} (headless build: --build-index, --lookup)", VERSION);
    }
}

pub fn print_entry(e: &model::Entry) {
    println!("head: {}  phonetic: {}  ar: {}", e.head, e.phonetic, e.head_ar);
    for (i, s) in e.senses.iter().enumerate() {
        println!("  {}. [{}] {}", i + 1, s.pos, s.text);
        for a in s.ar.iter() {
            println!("     ar: {}", a);
        }
        if !s.example.is_empty() {
            println!("     ex: {}", s.example);
        }
    }
    println!("  src: {}", e.sources.join(" · "));
            }
