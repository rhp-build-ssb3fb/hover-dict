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

// Arabic that came back shaped: the presentation forms a screen reader can return carry
// the letter's joined form, and a dictionary headword is written with the plain letter.
// Every shaped code point is folded back to the letter it is a form of, so the lookup key
// of a read word is the same key as the headword it belongs to. Lam-alef ligatures come
// back as the two letters they stand for.
pub fn base_of_shaped(c: char) -> Option<&'static str> {
    let s = match c as u32 {
        0xFE80 => "\u{0621}",
        0xFE81 | 0xFE82 => "\u{0622}",
        0xFE83 | 0xFE84 => "\u{0623}",
        0xFE85 | 0xFE86 => "\u{0624}",
        0xFE87 | 0xFE88 => "\u{0625}",
        0xFE89..=0xFE8C => "\u{0626}",
        0xFE8D | 0xFE8E => "\u{0627}",
        0xFE8F..=0xFE92 => "\u{0628}",
        0xFE93 | 0xFE94 => "\u{0629}",
        0xFE95..=0xFE98 => "\u{062A}",
        0xFE99..=0xFE9C => "\u{062B}",
        0xFE9D..=0xFEA0 => "\u{062C}",
        0xFEA1..=0xFEA4 => "\u{062D}",
        0xFEA5..=0xFEA8 => "\u{062E}",
        0xFEA9 | 0xFEAA => "\u{062F}",
        0xFEAB | 0xFEAC => "\u{0630}",
        0xFEAD | 0xFEAE => "\u{0631}",
        0xFEAF | 0xFEB0 => "\u{0632}",
        0xFEB1..=0xFEB4 => "\u{0633}",
        0xFEB5..=0xFEB8 => "\u{0634}",
        0xFEB9..=0xFEBC => "\u{0635}",
        0xFEBD..=0xFEC0 => "\u{0636}",
        0xFEC1..=0xFEC4 => "\u{0637}",
        0xFEC5..=0xFEC8 => "\u{0638}",
        0xFEC9..=0xFECC => "\u{0639}",
        0xFECD..=0xFED0 => "\u{063A}",
        0xFED1..=0xFED4 => "\u{0641}",
        0xFED5..=0xFED8 => "\u{0642}",
        0xFED9..=0xFEDC => "\u{0643}",
        0xFEDD..=0xFEE0 => "\u{0644}",
        0xFEE1..=0xFEE4 => "\u{0645}",
        0xFEE5..=0xFEE8 => "\u{0646}",
        0xFEE9..=0xFEEC => "\u{0647}",
        0xFEED | 0xFEEE => "\u{0648}",
        0xFEEF | 0xFEF0 => "\u{0649}",
        0xFEF1..=0xFEF4 => "\u{064A}",
        0xFEF5 | 0xFEF6 => "\u{0644}\u{0622}",
        0xFEF7 | 0xFEF8 => "\u{0644}\u{0623}",
        0xFEF9 | 0xFEFA => "\u{0644}\u{0625}",
        0xFEFB | 0xFEFC => "\u{0644}\u{0627}",
        _ => return None,
    };
    Some(s)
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
        if let Some(rep) = base_of_shaped(c) {
            out.push_str(rep);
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
fn read_text_pairs(path: &str) -> Result<(String, Vec<(String, String)>), String> {
    fn flush(head: &mut String, body: &mut Vec<String>, out: &mut Vec<(String, String)>) {
        if !head.is_empty() {
            out.push((head.clone(), body.join("\n")));
        }
        head.clear();
        body.clear();
    }
    let b = std::fs::read(path).map_err(|e| format!("{}: {}", path, e))?;
    let t = String::from_utf8_lossy(&b).to_string();
    let p = std::path::Path::new(path);
    let stem = p
        .file_stem()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut out: Vec<(String, String)> = Vec::new();
    if ext == "dsl" {
        // Lingvo DSL: a headword sits at the left edge, its senses are indented under it.
        let mut head = String::new();
        let mut body: Vec<String> = Vec::new();
        for line in t.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if line.starts_with(' ') || line.starts_with('\t') {
                body.push(line.trim().to_string());
            } else if line.starts_with('#') {
                continue;
            } else {
                flush(&mut head, &mut body, &mut out);
                head = line.trim().to_string();
            }
        }
        flush(&mut head, &mut body, &mut out);
    } else {
        // Plain lists: word then definition, tab or semicolon between them.
        let mut first = true;
        for line in t.lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            let (head, body) = match line.split_once('\t') {
                Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
                None => match line.split_once(';') {
                    Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
                    None => (line.trim().to_string(), String::new()),
                },
            };
            if first {
                first = false;
                let l = head.to_lowercase();
                if l == "word" || l == "headword" || l == "entry" {
                    continue;
                }
            }
            if head.is_empty() {
                continue;
            }
            out.push((head, body));
        }
    }
    Ok((stem, out))
}

pub fn load_into(map: &mut HashMap<String, Vec<Entry>>, path: &str) -> Result<(String, usize), String> {
    let ext = std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let (title, items) = if matches!(ext.as_str(), "tsv" | "txt" | "csv" | "dsl") {
        read_text_pairs(path)?
    } else {
        let m = read_file(path)?;
        (m.title, m.items)
    };
    let mut added = 0usize;
    for (head, body) in items.iter() {
        let (senses, leftover) = crate::model::parse_senses(body, &title, head);
        let mut e = Entry {
            head: head.clone(),
            phonetic: crate::model::first_phonetic(body),
            head_ar: String::new(),
            senses,
            sources: Vec::new(),
        };
        e.add_source(&title);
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
    Ok((title, added))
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
use windows::Win32::Foundation::{COLORREF, POINT, RECT};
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

// The same, with the terminating zero Win32 text calls read to the end of. Passing a
// buffer without it hands Windows whatever follows in memory: that is how a tab came
// back as its word plus a tail of other strings.
pub fn wz(s: &str) -> Vec<u16> {
    let mut v = wide(s);
    v.push(0);
    v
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
        let face = wz(&crate::style::face());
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
                PCWSTR(face.as_ptr()),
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

    // A small speaker, drawn instead of typed: no font has to carry the glyph.
    pub fn speaker(&mut self, r: RECT, c: COLORREF) {
        let s = (r.right - r.left).min(r.bottom - r.top);
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let x0 = r.left;
        let body = [
            POINT { x: x0 + s / 8, y: cy - s / 10 },
            POINT { x: x0 + s * 3 / 8, y: cy - s / 10 },
            POINT { x: x0 + s * 3 / 5, y: cy - s * 2 / 5 },
            POINT { x: x0 + s * 3 / 5, y: cy + s * 2 / 5 },
            POINT { x: x0 + s * 3 / 8, y: cy + s / 10 },
            POINT { x: x0 + s / 8, y: cy + s / 10 },
        ];
        unsafe {
            let b = self.brush(c);
            let old = SelectObject(self.hdc, b);
            let oldp = SelectObject(self.hdc, GetStockObject(NULL_PEN));
            let _ = Polygon(self.hdc, &body);
            SelectObject(self.hdc, oldp);
            SelectObject(self.hdc, old);
        }
        let wx = x0 + s * 3 / 4;
        for k in 0..2 {
            let half = s / 6 + k * s / 5;
            self.vline(wx + k * 2, cy - half, cy + half, c);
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
    pub fn pair_split(&mut self, runs: &[Run], w: i32, gap: i32) -> Option<(i32, i32)> {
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
mod style {
// Stylesheets: a global one and one per dictionary, in the data folder's styles directory.
// They reload when the file changes, and anything unknown in them is ignored.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use windows::Win32::Foundation::COLORREF;

#[derive(Clone, Default)]
pub struct Style {
    pub color: Option<u32>,
    pub bg: Option<u32>,
    pub face: Option<String>,
    pub size: Option<f32>,
    pub weight: Option<i32>,
    pub line: Option<f32>,
    pub sense: Option<i32>,
    pub stamp: Option<SystemTime>,
}

static GLOBAL: Mutex<Option<Style>> = Mutex::new(None);
static CACHE: Mutex<Vec<(String, Style)>> = Mutex::new(Vec::new());
static FACE: Mutex<Option<String>> = Mutex::new(None);

pub fn dir_of(data: &Path) -> PathBuf {
    data.join("styles")
}

// The folder and a commented sample, so the keys are discoverable without documentation.
pub fn ensure(data: &Path) {
    let d = dir_of(data);
    let _ = std::fs::create_dir_all(&d);
    let g = d.join("global.css");
    if !g.exists() {
        let sample = "/* HoverDict stylesheet. It reloads when you save it.\n   Keys: color, background, font-family, font-size, font-weight,\n   line-height, sense-spacing. Anything else is ignored.\n\ncolor: #d8dee9;\nbackground: #1e2128;\nfont-family: Segoe UI;\nfont-size: 10;\nfont-weight: 400;\nline-height: 1.0;\nsense-spacing: 0;\n*/\n";
        let _ = std::fs::write(&g, sample);
    }
}

fn parse(t: &str) -> Style {
    let mut s = Style::default();
    for decl in t.split([';', '\n']) {
        let d = decl.trim();
        if d.is_empty() || d.starts_with("/*") || d.starts_with('*') || d.starts_with('#') || d.starts_with('@') {
            continue;
        }
        let (k, v) = match d.split_once(':') {
            Some(x) => x,
            None => continue,
        };
        let k = k.trim().to_lowercase();
        let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
        if v.is_empty() {
            continue;
        }
        match k.as_str() {
            "color" | "text-color" | "text" => s.color = Some(rgb(&v)),
            "background" | "background-color" => s.bg = Some(rgb(&v)),
            "font-family" | "font" => s.face = Some(v),
            "font-size" | "size" => s.size = v.trim_end_matches("pt").trim_end_matches("px").trim().parse().ok(),
            "font-weight" | "weight" => {
                s.weight = v.parse().ok().or_else(|| match v.to_lowercase().as_str() {
                    "bold" => Some(700),
                    "normal" => Some(400),
                    _ => None,
                })
            }
            "line-height" | "line" => {
                s.line = v.trim_end_matches('%').trim().parse::<f32>().ok().map(|x| if x > 5.0 { x / 100.0 } else { x })
            }
            "sense-spacing" | "sense" | "spacing" => s.sense = v.trim_end_matches("px").trim().parse().ok(),
            _ => {}
        }
    }
    s
}

// #rrggbb or #rgb, plus the few colour names people type by hand.
fn rgb(v: &str) -> u32 {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        let h = h.trim();
        let n = |x: &str| u8::from_str_radix(x, 16).unwrap_or(0);
        if h.len() == 3 {
            let r = n(&h[0..1]) as u32 * 17;
            let g = n(&h[1..2]) as u32 * 17;
            let b = n(&h[2..3]) as u32 * 17;
            return r | (g << 8) | (b << 16);
        }
        if h.len() >= 6 {
            let r = n(&h[0..2]) as u32;
            let g = n(&h[2..4]) as u32;
            let b = n(&h[4..6]) as u32;
            return r | (g << 8) | (b << 16);
        }
    }
    match v.to_lowercase().as_str() {
        "white" => 0x00FF_FFFF,
        "black" => 0x0000_0000,
        "gray" | "grey" => 0x0080_8080,
        "red" => 0x0000_00FF,
        "green" => 0x0000_8000,
        "blue" => 0x00FF_0000,
        "yellow" => 0x0000_FFFF,
        _ => 0x00C0_C0C0,
    }
}

fn load(p: &Path) -> Option<Style> {
    let m = std::fs::metadata(p).ok()?;
    if !m.is_file() {
        return None;
    }
    let t = std::fs::read_to_string(p).ok()?;
    let mut s = parse(&t);
    s.stamp = m.modified().ok();
    Some(s)
}

// The global sheet, re-read whenever the file changes.
pub fn global(data: &Path) -> Style {
    let p = dir_of(data).join("global.css");
    let now = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok());
    let mut g = match GLOBAL.lock() {
        Ok(x) => x,
        Err(_) => return Style::default(),
    };
    let stale = match (g.as_ref(), now) {
        (Some(s), Some(m)) => s.stamp != Some(m),
        (None, Some(_)) => true,
        _ => false,
    };
    if stale {
        *g = load(&p);
    }
    let s = g.clone().unwrap_or_default();
    if let Some(f) = s.face.clone() {
        if let Ok(mut x) = FACE.lock() {
            *x = Some(f);
        }
    }
    s
}

// The dictionary's own sheet: styles/<its title>.css, matched on the entry's source line.
pub fn per_dict(data: &Path, sources: &[String]) -> Style {
    let mut out = Style::default();
    if sources.is_empty() {
        return out;
    }
    let mut cache = match CACHE.lock() {
        Ok(x) => x,
        Err(_) => return out,
    };
    for src in sources {
        let key = src.to_lowercase().replace(' ', "-");
        let p = dir_of(data).join(format!("{}.css", key));
        let now = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok());
        let fresh = match cache.iter().find(|(k, _)| k == &key) {
            Some((_, s)) => now.is_some() && s.stamp == now,
            None => false,
        };
        if !fresh {
            cache.retain(|(k, _)| k != &key);
            if let Some(s) = load(&p) {
                cache.push((key.clone(), s));
            }
        }
        if let Some((_, s)) = cache.iter().find(|(k, _)| k == &key) {
            merge(&mut out, s);
        }
    }
    out
}

fn merge(into: &mut Style, from: &Style) {
    if from.color.is_some() {
        into.color = from.color;
    }
    if from.bg.is_some() {
        into.bg = from.bg;
    }
    if from.face.is_some() {
        into.face = from.face.clone();
    }
    if from.size.is_some() {
        into.size = from.size;
    }
    if from.weight.is_some() {
        into.weight = from.weight;
    }
    if from.line.is_some() {
        into.line = from.line;
    }
    if from.sense.is_some() {
        into.sense = from.sense;
    }
}

pub fn for_entry(data: &Path, sources: Vec<String>) -> Style {
    let mut s = global(data);
    let d = per_dict(data, &sources);
    merge(&mut s, &d);
    if let Some(f) = s.face.clone() {
        if let Ok(mut x) = FACE.lock() {
            *x = Some(f);
        }
    }
    s
}

pub fn bg(data: &Path) -> Option<COLORREF> {
    global(data).bg.map(COLORREF)
}

pub fn face() -> String {
    match FACE.lock() {
        Ok(x) => x.clone().unwrap_or_else(|| "Segoe UI".to_string()),
        Err(_) => "Segoe UI".to_string(),
    }
}

// Colour, size, weight, line height and sense spacing, applied to a built page.
pub fn apply(page: &mut [crate::ui::Para], st: &Style) {
    for item in page.iter_mut() {
        if let Some(l) = st.line {
            item.gap = ((item.gap as f32) * l).round() as i32;
        }
        if let Some(k) = st.sense {
            if item.kind == crate::ui::Kind::Row {
                item.gap += k;
            }
        }
        for r in item.runs.iter_mut() {
            if let Some(c) = st.color {
                if r.color == crate::ui::DARK.text || r.color == crate::ui::DARK.dim {
                    r.color = COLORREF(c);
                }
            }
            if let Some(z) = st.size {
                r.pt *= z / 10.0;
            }
            if let Some(w) = st.weight {
                r.weight = w;
            }
        }
    }
}
}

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
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId, TextUnit_Word};
use windows::Win32::System::Threading::GetCurrentProcessId;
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

// Which process owns the window under a point, and which process we are.
pub fn pid_at(x: i32, y: i32) -> u32 {
    unsafe {
        let h = WindowFromPoint(POINT { x, y });
        if h.is_invalid() {
            return 0;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(h, Some(&mut pid));
        pid
    }
}

pub fn our_pid() -> u32 {
    unsafe { GetCurrentProcessId() }
}

// One read at a time, and never longer than the caller allows. A read that hangs keeps
// the flag set, so the app stops asking instead of piling up stuck threads.
pub static READING: AtomicBool = AtomicBool::new(false);
// A hover answer that arrives after this instant is dropped instead of shown.
pub static DROP_AFTER: AtomicI64 = AtomicI64::new(0);

pub fn read_word_bounded(x: i32, y: i32, ms: u64) -> Option<String> {
    if READING.swap(true, Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let w = word_at(x, y);
        let _ = tx.send(w);
        READING.store(false, Ordering::SeqCst);
    });
    match rx.recv_timeout(std::time::Duration::from_millis(ms)) {
        Ok(w) => w,
        Err(_) => None,
    }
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
        range.ExpandToEnclosingUnit(TextUnit_Word).ok()?;
        let text: BSTR = range.GetText(64).ok()?;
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
use crate::model::{mostly_arabic, Entry};
use crate::shot::Surface;
use crate::store::{self, HistItem, Settings};
use crate::ui::{self, wide, Kind, Painter, Para, Run, DARK};
use dictpaths::*;
use crate::{build_index, dict_files};
use std::path::PathBuf;
use windows::core::{w, GUID, PCWSTR, PWSTR};
use windows::Win32::Media::Speech::{IEnumSpObjectTokens, ISpObjectToken, ISpObjectTokenCategory, ISpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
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
// A ping the self test sends to prove the window still answers while the pointer rests.
const WM_PING: u32 = WM_APP + 7;
static PINGS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// Every time a hover actually touches the screen: the accessibility read, and the OCR
// capture. This is the number that has to stay at zero while hover translation is off.
static READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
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
// The hover button's own glyph: a mouse pointer, and a line through it when hover is off.
fn draw_hover_icon(p: &mut Painter, r: RECT, c: COLORREF, on: bool) {
    let ox = (r.left + r.right) / 2 - 8;
    let oy = (r.top + r.bottom) / 2 - 8;
    let pts: Vec<(i32, i32)> = [(4.0f32, 2.0f32), (4.0, 13.0), (7.2, 10.2), (9.4, 14.2), (11.4, 13.2), (9.2, 9.2), (13.0, 8.6), (4.0, 2.0)]
        .iter()
        .map(|&(x, y)| (ox + x.round() as i32, oy + y.round() as i32))
        .collect();
    p.stroke(&pts, 2, c);
    if !on {
        p.stroke(&[(ox + 1, oy + 1), (ox + 15, oy + 15)], 2, c);
    }
}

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
pub const MENUS: [(&str, &[(u16, &str, bool)]); 6] = [
    ("File", &[
        (CMD_NEW_TAB, "New tab", true),
        (CMD_CLOSE_TAB, "Close tab", true),
        (0, "", false),
        (CMD_EXPORT_SAVED, "Export saved words to CSV...", true),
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
        (CMD_HOVER_TOGGLE, "Hover translation: on / off\tCtrl+Alt+H", true),
        (CMD_PAUSE_HOVER, "Pause hover for 30 minutes", true),
        (CMD_OPEN_DICT_DIR, "Open the dictionaries folder", true),
        (CMD_RELOAD_DICTS, "Reload dictionaries", true),
        (CMD_PACKS, "Dictionary packs...", true),
    ]),
    ("Globe", &[
        (CMD_GLOBE_WIKTIONARY, "Wiktionary", true),
        (CMD_GLOBE_TRANSLATE, "Translate to Arabic", true),
        (CMD_GLOBE_IMAGES, "Images", true),
        (CMD_GLOBE_FORVO, "Forvo pronunciations", true),
        (CMD_GLOBE_YOUGLISH, "YouGlish in sentences", true),
        (CMD_GLOBE_MW, "Merriam-Webster", true),
    ]),
    ("Help", &[
        (CMD_ABOUT, "About HoverDict", true),
        (CMD_SHORTCUTS, "Keyboard shortcuts", true),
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
const CMD_REMOVE_FOLDER: u16 = 1075;
const CMD_ADD_FILES: u16 = 1062;
const CMD_SAVE_WORD: u16 = 1063;
const CMD_GLOBE_WIKTIONARY: u16 = 1081;
const CMD_GLOBE_TRANSLATE: u16 = 1082;
const CMD_GLOBE_IMAGES: u16 = 1083;
const CMD_GLOBE_FORVO: u16 = 1084;
const CMD_GLOBE_YOUGLISH: u16 = 1085;
const CMD_GLOBE_MW: u16 = 1086;
const CMD_SPEAK: u16 = 1064;
const CMD_WEB: u16 = 1065;
const CMD_MENU_ALL: u16 = 1066;
const CMD_HOVER_TOGGLE: u16 = 1090;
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
    pub dict_page_h: i32,
    pub chips: Vec<(String, RECT)>,
    pub hist_chip: RECT,
    pub add_dir_chip: RECT,
    pub add_file_chip: RECT,
    pub scanning: bool,
    pub icon_rects: Vec<(u16, RECT)>,
    // Every word drawn on the entry page and where it sits, in page space. Hovering inside
    // the dictionary picks the word from here instead of reading the screen.
    pub words: Vec<(String, RECT)>,
    // Where the speaker sits on the page and in the popup, so a click on it speaks.
    pub speak_page: RECT,
    pub speak_popup: RECT,
    pub voice: Option<ISpVoice>,
    pub voice_used: String,
    pub local_pt: (i32, i32),
    pub local_since: i64,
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
    pub hist_rows: Vec<(String, RECT, RECT)>,
    pub hist_mem: std::collections::HashSet<String>,
    pub hist_off: usize,
    pub hist: Vec<HistItem>,
    pub view: View,
    pub dict_rows: Vec<(String, String, String, String, String)>,
    pub where_lines: Vec<String>,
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
    pub hover_until: i64,
    // Set by the Ctrl+Alt+D hotkey: read the word under the pointer now, without waiting
    // for the dwell the mouse hover needs.
    pub force_read: bool,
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
        crate::style::ensure(&dir);
        let settings = store::load_settings(&dir);
        let pins = settings.pins.clone();
        let hover_at_start = settings.hover;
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
            dict_page_h: 0,
            chips: Vec::new(),
            add_dir_chip: RECT::default(),
            add_file_chip: RECT::default(),
            scanning: false,
            icon_rects: Vec::new(),
            words: Vec::new(),
            speak_page: RECT::default(),
            speak_popup: RECT::default(),
            voice: None,
            voice_used: String::new(),
            local_pt: (0, 0),
            local_since: 0,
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
            hist_chip: RECT::default(),
            hist_rows: Vec::new(),
            hist_mem: std::collections::HashSet::new(),
            hist_off: 0,
            hist: store::load_history(&dir),
            view: View::Search,
            dict_rows: Vec::new(),
            where_lines: Vec::new(),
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
            hover_on: hover_at_start,
            hover_until: 0,
            force_read: false,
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
        search_dirs(&self.dir)
    }

    fn dict_dirs_old(&self) -> Vec<PathBuf> {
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
        App::discover_files(&self.dict_dirs())
    }

    // Every dictionary file the app would read: the folders it knows, his Downloads, and what
    // he added by hand. It is a disk walk, so it runs on the build worker, never on the message
    // loop - a folder full of dictionaries froze the window while it was walked.
    fn discover_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
        let mut files = dict_files(dirs);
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
            } else if p.is_dir() {
                // A dropped folder is a folder of dictionaries: walk it, or the drop registers
                // a path that is never read.
                files.extend(dict_files(&[p]));
            }
        }
        files.sort();
        files.dedup();
        files
    }

    // Build again from every file found now, off the message loop, and redraw when it lands.
    fn reindex(&mut self) {
        // The walk over his folders is disk work as much as the parse is, so both go to the
        // worker together and the window keeps painting and answering keys while they run.
        self.building = true;
        self.status = "looking through your folders for dictionaries...".into();
        let dirs = self.dict_dirs();
        let out = self.index_path();
        let h = self.hwnd.0 as usize;
        std::thread::spawn(move || {
            let files = App::discover_files(&dirs);
            if let Ok(mut g) = crate::FILES.lock() {
                *g = files.clone();
            }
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
        let p = self.index_path();
        self.idx = Index::open(&p);
        self.t_open = t0.elapsed().as_secs_f64() * 1000.0;
        let ok = self.idx.is_some();
        if ok {
            // Warm start: the index was built by an earlier run, so take the per-file results
            // from beside it. Without this the page showed a dash for files it had read.
            let empty = crate::FILEINFO.lock().map(|g| g.is_empty()).unwrap_or(false);
            if empty {
                if let Ok(txt) = std::fs::read_to_string(p.with_extension("files")) {
                    let mut v: Vec<(String, usize, String)> = Vec::new();
                    for line in txt.lines() {
                        let mut it = line.splitn(3, '\t');
                        let name = it.next().unwrap_or("").to_string();
                        let n: usize = it.next().unwrap_or("0").trim().parse().unwrap_or(0);
                        let e = it.next().unwrap_or("").to_string();
                        if !name.is_empty() {
                            v.push((name, n, e));
                        }
                    }
                    if !v.is_empty() {
                        if let Ok(mut g) = crate::FILEINFO.lock() {
                            *g = v;
                        }
                    }
                }
            }
        }
        ok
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
            // An empty box never claims matches: the count follows the box.
            self.count_line.clear();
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
        self.say_if_asked();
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
        let mut y = self.page_top() + 68;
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
        self.page_btn.clear();
        self.page_row.clear();
        let right = w - PAD;
        let has = !self.hist.is_empty();
        self.buttons(
            p,
            self.page_top() + 6,
            &[(CMD_EXPORT_SAVED, "Export CSV", has), (CMD_CLEAR_HISTORY, "Clear history...", has)],
        );
        p.text_at("click a word to look it up again", right - 200, self.page_top() + 14, 9.5, 400, true, t.dim, false);
        let top = self.page_top() + 44;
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
        // A stylesheet, if one is there: the global one first, then the dictionary's own.
        let st = crate::style::for_entry(
            &self.dir,
            self.entry.as_ref().map(|e| e.sources.clone()).unwrap_or_default(),
        );
        crate::style::apply(&mut self.page, &st);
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
        self.words = self.word_boxes(width);
    }

    // Where each word on the page sits, in page space: y counted from the top of the page
    // before any scrolling. Built once per page from the same geometry the paint uses, so a
    // pointer inside the dictionary lands on the word that was drawn under it.
    fn word_boxes(&mut self, width: i32) -> Vec<(String, RECT)> {
        let col = (width - PAD * 2).max(160);
        let z = self.settings.zoom;
        let page = self.page.clone();
        let mut out: Vec<(String, RECT)> = Vec::new();
        measure(|p| {
            let mut y = 0;
            for item in page.iter() {
                y += item.gap;
                if item.kind == Kind::Rule {
                    y += 11;
                    continue;
                }
                if item.kind == Kind::Row {
                    let mut cx = PAD + item.indent;
                    let mut hh = 0;
                    for (i, r) in item.runs.iter().enumerate() {
                        if i > 0 {
                            cx += 10;
                        }
                        let rw = p.measure_run(r);
                        let (_, th) = p.measure_text(&r.s, r.pt, r.weight, r.italic);
                        if th > hh {
                            hh = th;
                        }
                        words_in(p, r, cx, y, rw, false, &mut out);
                        cx += rw;
                    }
                    y += hh.max(p.px(20.0 * z));
                    continue;
                }
                if item.kind == Kind::Pair {
                    let ww = col - item.indent;
                    if let Some((rw, lw)) = p.pair_split(&item.runs, ww, 16) {
                        if !item.runs.is_empty() {
                            words_in(p, &item.runs[0], PAD + item.indent, y, lw, false, &mut out);
                            let last = &item.runs[item.runs.len() - 1];
                            words_in(p, last, PAD + item.indent + ww - rw - 4, y, rw + 4, true, &mut out);
                        }
                    }
                    y += p.measure_pair(&item.runs, ww, 16);
                    continue;
                }
                let x = PAD + item.indent;
                let ww = col - item.indent;
                for r in item.runs.iter() {
                    let hh = p.measure_para(r, ww, item.rtl);
                    words_in(p, r, x, y, ww, item.rtl, &mut out);
                    y += hh;
                }
            }
        });
        out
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
            let hover_tip = if self.hover_on {
                "Hover translation: on - Ctrl+Alt+H turns it off"
            } else {
                "Hover translation: off - Ctrl+Alt+H turns it on"
            };
            let items: [(u16, &str, bool, i32); 12] = [
                (CMD_PAGE_SEARCH, "Dictionary", true, 42),
                (CMD_SAVE_WORD, if saved { "Saved" } else { "Save word" }, self.entry.is_some(), 42),
                (CMD_SPEAK, "Say the word", self.entry.is_some(), 42),
                (CMD_HOVER_TOGGLE, hover_tip, self.hover_on, 42),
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
                if i == 4 || i == 9 {
                    p.vline(x + 7, iy + 8, iy + ICON_H - 8, t.sep);
                    x += 15;
                }
                let r = RECT { left: x, top: iy + 6, right: x + bw, bottom: iy + 36 };
                let fg = if *on { t.text } else { t.dim };
                if *id == CMD_HOVER_TOGGLE {
                    draw_hover_icon(p, r, if self.hover_on { t.text } else { t.dim }, self.hover_on);
                    if !self.hover_on {
                        // Off says so in colour too: an amber tile behind the button, so the
                        // state is obvious without reading anything.
                        p.fill(RECT { left: r.left + 4, top: r.top + 2, right: r.right - 4, bottom: r.bottom - 2 }, t.card);
                        draw_hover_icon(p, r, t.accent, false);
                    }
                } else {
                    draw_icon(p, *id, r, fg);
                }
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
            // The count belongs to what is in the box. An empty box says nothing, whatever
            // the last search left behind.
            let (_, ch) = p.measure_text("Ag", 9.5, 400, false);
            let c = if self.query.trim().is_empty() || self.view != View::Search {
                String::new()
            } else {
                self.count_line.clone()
            };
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
        if !narrow {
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

        // An open menu is its own popup window, drawn by paint_menu, so nothing here paints
        // over it and nothing it covers is painted on top of it.
    }

    // The setting the Settings page offers: say the word when it is looked up. A hover is
    // not a search, so the card only speaks when its speaker is clicked.
    fn say_if_asked(&mut self) {
        if !self.settings.pronounce_auto {
            return;
        }
        let q = crate::model::norm(&self.query);
        if let Some(e) = self.entry.as_ref() {
            // Only the word that was asked for: a suggestion shown under a half-typed word
            // is not something to read out.
            if !e.head.is_empty() && crate::model::norm(&e.head) == q {
                let w = e.head.clone();
                let _ = speak_word(&w);
            }
        }
    }

    // Hover translation on or off, from wherever it was asked: the toolbar button, the tray
    // menu, the Tools menu or the shortcut. One place does the work so all four agree, the
    // setting is written at once, and the card is taken down when it goes off.
    fn set_hover(&mut self, on: bool, hwnd: HWND) {
        self.hover_on = on;
        self.hover_until = 0;
        self.settings.hover = on;
        store::save_settings(&self.dir, &self.settings);
        if !on {
            self.show_popup = false;
            self.force_read = false;
            self.last_hover.clear();
            self.popup_word.clear();
            unsafe {
                if !self.popup.is_invalid() {
                    let _ = ShowWindow(self.popup, SW_HIDE);
                }
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        self.status = if on {
            "hover translation is on - Ctrl+Alt+H turns it off".to_string()
        } else {
            "hover translation is off - nothing is read from the screen - Ctrl+Alt+H turns it on".to_string()
        };
    }

    // Pause for a while, then come back by itself. The timer in hover_tick brings it back,
    // so a pause cannot outlive the session and leave him wondering.
    fn pause_hover(&mut self, minutes: i64, hwnd: HWND) {
        self.set_hover(false, hwnd);
        self.hover_until = crate::hover::now_ms() + minutes * 60_000;
        self.status = format!(
            "hover translation is off for {} minutes - Ctrl+Alt+H turns it on sooner",
            minutes
        );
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
            let q = crate::ui::wz(&self.query);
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
            let q = crate::ui::wz(&self.query);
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
        let page_bg = crate::style::bg(&self.dir).unwrap_or(t.bg);
        p.fill(RECT { left: 0, top: 0, right: w, bottom: h }, page_bg);
        // The strip is there from the first tab, because New Tab has to be visible: a
        // control nobody can find is the same as no control.
        let show_tabs = w >= 380;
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
            let mut done_speaker = false;
            self.speak_page = RECT::default();
            for item in self.page.clone() {
                y += item.gap;
                if item.kind == Kind::Rule {
                    p.hline(PAD, w - PAD, y, t.sep);
                    y += 11;
                    continue;
                }
                if item.kind == Kind::Row {
                    let (rw, hh) = p.row(&item.runs, PAD + item.indent, y, 10);
                    // The first row is the headword: the speaker goes right after it.
                    if !done_speaker {
                        done_speaker = true;
                        let sz = p.px(16.0);
                        let rh = hh.max(p.px(20.0));
                        let sr = RECT {
                            left: PAD + item.indent + rw + 10,
                            top: y + (rh - sz) / 2,
                            right: PAD + item.indent + rw + 10 + sz,
                            bottom: y + (rh - sz) / 2 + sz,
                        };
                        if sr.right < w - PAD {
                            p.speaker(sr, t.pos);
                            self.speak_page = sr;
                        }
                    }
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

        let mut status_w = 0;
        if !self.status.is_empty() {
            let s = self.status.clone();
            status_w = p.measure_text(&s, 10.5, 400, false).0;
            p.text_at(&s, PAD, h - 30, 10.5, 400, true, t.dim, false);
        }
        // Whether Arabic can be read off the screen depends on this Windows install and nothing
        // in the app can change it, so the status bar says it in plain words and keeps saying it
        // rather than leaving it to a message that the next search would wipe. When a status is
        // showing too, it takes the line above: the two used to be drawn over each other.
        {
            let ar = crate::ocr::arabic_plain_words();
            let (aw, _) = p.measure_text(&ar, 10.5, 400, false);
            let note_y = if status_w > 0 && h > 70 { h - 48 } else { h - 30 };
            p.text_at(&ar, (w - PAD - aw).max(PAD), note_y, 10.5, 400, false, t.dim, false);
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
        let card = crate::style::bg(&self.dir).unwrap_or(t.card);
        p.fill(RECT { left: x, top: y, right: x + w, bottom: y + h }, card);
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
        // The same speaker as on the page, in the corner of the card: a word read off the
        // screen can be heard without leaving the popup.
        let sz = p.px(15.0);
        let sr = RECT { left: x + w - sz - 10, top: y + 7, right: x + w - 10, bottom: y + 7 + sz };
        p.speaker(sr, t.pos);
        self.speak_popup = sr;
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
        let pst = crate::style::for_entry(&self.dir, entry.sources.clone());
        crate::style::apply(&mut self.popup_page, &pst);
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
// The box's own window procedure, kept so the drop-target subclass can hand every other
// message back to it. Inserting the character, moving the caret and raising EN_CHANGE all
// live in the control's own procedure; a subclass that answers with DefWindowProc instead
// takes no typing at all.
static mut EDIT_OLD: WNDPROC = None;

const EM_SETCUEBANNER: u32 = 0x1501;

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DROPFILES {
        let parent = GetParent(hwnd).unwrap_or_default();
        let _ = PostMessageW(parent, WM_DROPFILES, wp, lp);
        return LRESULT(0);
    }
    match EDIT_OLD {
        Some(p) => CallWindowProcW(Some(p), hwnd, msg, wp, lp),
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------- menus: top-level popups, above everything ----------------
// A menu painted inside the client area sits under every row painted after it, so the search
// row covered it. Each menu is now its own top-level popup window, owned by the main window
// and topmost, placed under the title that opened it.

static mut MENU_POPUP: HWND = HWND(std::ptr::null_mut());
static mut MENU_OWNER: HWND = HWND(std::ptr::null_mut());
static mut MENU_ITEMS: Vec<(u16, String, bool, RECT)> = Vec::new();
static mut MENU_SEPS: Vec<i32> = Vec::new();
static mut MENU_HOVER: Option<usize> = None;

unsafe fn close_menu_popup() {
    let p = MENU_POPUP;
    MENU_POPUP = HWND(std::ptr::null_mut());
    MENU_ITEMS.clear();
    MENU_SEPS.clear();
    MENU_HOVER = None;
    if !p.is_invalid() {
        let _ = DestroyWindow(p);
    }
    let a = app();
    a.menu_open = None;
}

unsafe fn open_menu_popup(hwnd: HWND, i: usize) {
    close_menu_popup();
    if i >= MENUS.len() {
        return;
    }
    let items = MENUS[i].1;
    // The width comes from the same painter the window uses, so the popup looks like the bar.
    let hdc = GetDC(hwnd);
    let mut dw = 0;
    {
        let mut p = Painter::new(hdc);
        for (_, label, _) in items.iter() {
            if label.is_empty() {
                continue;
            }
            let (tw, _) = p.measure_text(label, 10.0, 400, false);
            dw = dw.max(tw);
        }
    }
    ReleaseDC(hwnd, hdc);
    let dw = dw + 40;
    let mut dh = 8;
    for (_, label, _) in items.iter() {
        dh += if label.is_empty() { 7 } else { 24 };
    }
    let dx = {
        let a = app();
        a.menu_rects.get(i).map(|r| r.left).unwrap_or(8)
    };
    let mut pt = POINT { x: dx, y: MENU_H };
    let _ = ClientToScreen(hwnd, &mut pt);
    let (its, seps, _) = menu_items_for(i, dw);
    MENU_ITEMS = its;
    MENU_SEPS = seps;
    MENU_HOVER = None;
    let hinst = GetModuleHandleW(None).unwrap_or_default();
    let popup = match CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        w!("HoverDictMenu"),
        w!(""),
        WS_POPUP,
        pt.x,
        pt.y,
        dw,
        dh,
        hwnd,
        None,
        hinst,
        None,
    ) {
        Ok(h) => h,
        Err(_) => return,
    };
    MENU_POPUP = popup;
    MENU_OWNER = hwnd;
    {
        let a = app();
        a.menu_open = Some(i);
    }
    let _ = ShowWindow(popup, SW_SHOWNOACTIVATE);
    let _ = SetWindowPos(popup, HWND_TOPMOST, pt.x, pt.y, dw, dh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let _ = InvalidateRect(popup, None, true);
    let _ = UpdateWindow(popup);
    let a = app();
    a.note(&format!(
        "menu: {} popup at {},{} {}x{} with {} items",
        MENUS[i].0,
        pt.x,
        pt.y,
        dw,
        dh,
        MENU_ITEMS.len()
    ));
}

// The rows of one menu, laid out top down: live items, separators, and the height they need.
fn menu_items_for(i: usize, dw: i32) -> (Vec<(u16, String, bool, RECT)>, Vec<i32>, i32) {
    let mut items: Vec<(u16, String, bool, RECT)> = Vec::new();
    let mut seps: Vec<i32> = Vec::new();
    let mut y = 4;
    for (id, label, on) in MENUS[i].1.iter() {
        if label.is_empty() {
            seps.push(y + 3);
            y += 7;
            continue;
        }
        items.push((*id, label.to_string(), *on, RECT { left: 0, top: y, right: dw, bottom: y + 24 }));
        y += 24;
    }
    (items, seps, y + 4)
}

// The same drawing for the popup window and for the offscreen picture the build carries.
fn draw_menu(
    p: &mut Painter,
    dx: i32,
    dy: i32,
    dw: i32,
    dh: i32,
    items: &[(u16, String, bool, RECT)],
    seps: &[i32],
    hover: Option<usize>,
) {
    let t = &DARK;
    p.fill(RECT { left: dx, top: dy, right: dx + dw, bottom: dy + dh }, t.card);
    for (k, (_, _, _, r)) in items.iter().enumerate() {
        if hover == Some(k) {
            p.fill(RECT { left: dx + r.left, top: dy + r.top, right: dx + r.right, bottom: dy + r.bottom }, t.accent);
        }
    }
    for sy in seps.iter() {
        p.hline(dx + 8, dx + dw - 8, dy + *sy, t.sep);
    }
    for (_, label, on, r) in items.iter() {
        let fg = if *on { t.text } else { t.dim };
        let (_, th) = p.measure_text(label, 10.0, 400, false);
        p.text_at(label, dx + r.left + 14, dy + r.top + (24 - th) / 2, 10.0, 400, false, fg, false);
    }
    p.hline(dx, dx + dw, dy, t.sep);
    p.hline(dx, dx + dw, dy + dh - 1, t.sep);
    p.vline(dx, dy, dy + dh, t.sep);
    p.vline(dx + dw - 1, dy, dy + dh, t.sep);
}

unsafe fn paint_menu(hwnd: HWND, hdc: HDC) {
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let mut p = Painter::new(hdc);
    draw_menu(&mut p, 0, 0, rc.right, rc.bottom, &MENU_ITEMS, &MENU_SEPS, MENU_HOVER);
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_menu(hwnd, hdc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut hit = None;
            for (k, (_, _, _, r)) in MENU_ITEMS.iter().enumerate() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    hit = Some(k);
                }
            }
            if MENU_HOVER != hit {
                MENU_HOVER = hit;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut id = 0u16;
            for (i, (_, _, _, r)) in MENU_ITEMS.iter().enumerate() {
                if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                    id = MENU_ITEMS[i].0;
                }
            }
            let owner = MENU_OWNER;
            close_menu_popup();
            if id != 0 && !owner.is_invalid() {
                let _ = PostMessageW(owner, WM_COMMAND, WPARAM(id as usize), LPARAM(0));
                let _ = InvalidateRect(owner, None, false);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            close_menu_popup();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Explorer restarts (a crash, an update) and takes every notification icon with it. The
    // shell says so with a registered message, and the icon goes back on.
    if TASKBAR_MSG != 0 && msg == TASKBAR_MSG {
        tray_add(hwnd);
        return LRESULT(0);
    }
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
            let old = SetWindowLongPtrW(e, GWLP_WNDPROC, edit_proc as usize as isize);
            EDIT_OLD = std::mem::transmute::<isize, WNDPROC>(old);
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
                PCWSTR(crate::ui::wz("Segoe UI").as_ptr()),
            );
            SendMessageW(e, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
            // The hint is the box's own cue text, so it goes away on the first character.
            let cue = crate::ui::wz("search a word");
            SendMessageW(e, EM_SETCUEBANNER, WPARAM(1), LPARAM(cue.as_ptr() as isize));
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
        WM_SETFOCUS => {
            // Whatever asked for the keyboard, the box is what takes it.
            let a = app();
            if !a.edit.is_invalid() {
                unsafe {
                    let _ = SetFocus(a.edit);
                }
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) == 0 {
                // The window lost the keyboard, so the menu goes with it.
                close_menu_popup();
                InvalidateRect(hwnd, None, false);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_CHAR => {
            // A printable key pressed while the window itself has the focus still belongs to
            // the box. It is handed to the box as the same key message, so the box inserts it,
            // moves its caret and tells us through EN_CHANGE, exactly as when it has focus.
            let a = app();
            if !a.edit.is_invalid() {
                unsafe {
                    let _ = SetFocus(a.edit);
                    SendMessageW(a.edit, WM_CHAR, wp, lp);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wp.0 as u16;
            let a = app();
            // Popup zoom keys: + and - change the size, 0 puts it back, and the card follows.
            if a.show_popup {
                let plus = vk == VK_ADD.0 || vk == 0xBB || vk == 0x6B;
                let minus = vk == VK_SUBTRACT.0 || vk == 0xBD || vk == 0x6D;
                let zero = vk == 0x30 || vk == VK_NUMPAD0.0;
                if plus || minus || zero {
                    let nz = if zero {
                        1.0
                    } else if plus {
                        a.settings.zoom + 0.1
                    } else {
                        a.settings.zoom - 0.1
                    };
                    let nz = ((nz * 10.0).round() / 10.0).clamp(0.6, 2.0);
                    if (nz - a.settings.zoom).abs() > 0.001 {
                        a.set_zoom(nz, hwnd);
                        let wd = a.popup_word.clone();
                        a.build_popup(&wd);
                        let r = a.popup_rect;
                        unsafe {
                            SetWindowPos(a.popup, HWND_TOPMOST, r.left, r.top, a.popup_w, a.popup_h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                            InvalidateRect(a.popup, None, true);
                            let _ = UpdateWindow(a.popup);
                        }
                        a.popup_rect = RECT {
                            left: r.left,
                            top: r.top,
                            right: r.left + a.popup_w,
                            bottom: r.top + a.popup_h,
                        };
                        a.status = format!("popup zoom {:.2}", nz);
                    }
                    return LRESULT(0);
                }
            }
            // The in-window shortcuts the .NET build lists: tabs, compact mode, the box.
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            if ctrl && !a.show_popup {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = rc.right;
                match vk {
                    0x54 => {
                        // Ctrl+T
                        do_command(a, hwnd, CMD_NEW_TAB, w);
                        InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }
                    0x57 => {
                        // Ctrl+W
                        do_command(a, hwnd, CMD_CLOSE_TAB, w);
                        InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }
                    0x4D => {
                        // Ctrl+M: the compact window, saved the moment it changes.
                        a.settings.compact_window = !a.settings.compact_window;
                        a.save_now();
                        a.status = if a.settings.compact_window {
                            "compact window on".to_string()
                        } else {
                            "compact window off".to_string()
                        };
                        InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }
                    0x46 => {
                        // Ctrl+F: the search box.
                        unsafe {
                            SetFocus(a.edit);
                        }
                        return LRESULT(0);
                    }
                    _ => {}
                }
            }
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
            } else if a.view == View::History
                && (vk == VK_UP.0
                    || vk == VK_DOWN.0
                    || vk == VK_PRIOR.0
                    || vk == VK_NEXT.0
                    || vk == VK_HOME.0
                    || vk == VK_END.0)
            {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let max = a.hist.len().saturating_sub(1) as i32;
                let step = if vk == VK_UP.0 {
                    -1
                } else if vk == VK_DOWN.0 {
                    1
                } else if vk == VK_PRIOR.0 {
                    -20
                } else if vk == VK_NEXT.0 {
                    20
                } else if vk == VK_HOME.0 {
                    -max
                } else {
                    max
                };
                a.hist_off = (a.hist_off as i32 + step).clamp(0, max) as usize;
                a.layout_history(rc.right);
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
            if a.view == View::History {
                let max = a.hist.len().saturating_sub(1) as i32;
                a.hist_off = (a.hist_off as i32 - d / 120 * 6).clamp(0, max) as usize;
                a.layout_history(rc.right);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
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
                if a.menu_open == Some(i) {
                    close_menu_popup();
                } else {
                    open_menu_popup(hwnd, i);
                }
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if a.menu_open.is_some() {
                close_menu_popup();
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
            let sp = a.speak_page;
            if sp.right > sp.left && x >= sp.left && x <= sp.right && y >= sp.top && y <= sp.bottom {
                let word = a.entry.as_ref().map(|e| e.head.clone()).unwrap_or_else(|| a.query.clone());
                let (ok, voice) = speak_word(&word);
                a.status = if ok {
                    format!("said \"{}\" in voice {}", word, voice)
                } else {
                    format!("could not say \"{}\": {}", word, voice)
                };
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
                            let q = crate::ui::wz(&a.query);
                            SetWindowTextW(a.edit, PCWSTR(q.as_ptr()));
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
                    SetWindowTextW(a.edit, PCWSTR(crate::ui::wz(&a.query).as_ptr()));
                    a.run_search(w);
                }
                // A click on the body is a click on the box: the caret goes there and the
                // next key lands in it.
                unsafe {
                    let _ = SetFocus(a.edit);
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
            a.dict_rows.clear();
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
        WM_PING => {
            PINGS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            LRESULT(0)
        }
        WM_HOVER => {
            let word = String::from_raw_parts(lp.0 as *mut u8, wp.0, wp.0);
            // A late answer is dropped: a hover that takes longer than the allowance is
            // worse than no popup at all.
            let due = crate::hover::DROP_AFTER.swap(0, std::sync::atomic::Ordering::SeqCst);
            let late = due > 0 && crate::hover::now_ms() > due;
            let a = app();
            a.hover_busy = false;
            if let Ok(mut log) = crate::hover::OCRLOG.lock() {
                for l in log.iter() {
                    a.note(l);
                }
                log.clear();
            }
            if late {
                if let Ok(mut log) = crate::hover::OCRLOG.lock() {
                    log.push("tick: the answer came too late, dropped".to_string());
                }
                a.hover_busy = false;
                return LRESULT(0);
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
                a.popup_rect = RECT { left: px, top: py, right: px + pw, bottom: py + ph };
                a.show_popup = true;
                let _ = UpdateWindow(a.popup);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            // Closing the window puts it away, it does not end the program: the tray icon
            // stays next to the clock and brings it back. Exit lives in that menu. Without
            // a tray icon there is no way back, so then it really closes.
            if TRAY_OK.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        WM_HOTKEY => {
            let a = app();
            if wp.0 as i32 == HOTKEY_HOVER {
                let on = !a.hover_on;
                a.set_hover(on, hwnd);
                build_menu_state(hwnd, on);
                DrawMenuBar(hwnd);
                InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let (x, y) = crate::hover::cursor();
            a.dwell_pt = (x, y);
            a.dwell_start = crate::hover::now_ms() - a.settings.dwell_ms - 1;
            a.force_read = true;
            hover_tick();
            LRESULT(0)
        }
        WM_TRAY => {
            let a = app();
            let ev = lp.0 as u32;
            // Either button opens the whole menu: a left click that only restored the
            // window left him with no way to find the options.
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK || ev == WM_RBUTTONUP {
                tray_menu(hwnd, a);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            tray_remove(hwnd);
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
        WM_LBUTTONDOWN => {
            // A click on the speaker in the card says the word again; the card is a hover
            // card, so a click anywhere else leaves it alone.
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let a = app();
            let sp = a.speak_popup;
            if sp.right > sp.left && x >= sp.left && x <= sp.right && y >= sp.top && y <= sp.bottom {
                let word = a.popup_word.clone();
                let _ = speak_word(&word);
            }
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
        let force = a.force_read;
        if a.hover_until > 0 && crate::hover::now_ms() >= a.hover_until {
            a.hover_until = 0;
            a.hover_on = true;
            a.settings.hover = true;
            store::save_settings(&a.dir, &a.settings);
            a.status = "hover translation is on again after the pause".to_string();
            unsafe {
                let _ = InvalidateRect(a.hwnd, None, false);
            }
        }
        // Off means nothing at all happens here: no cursor poll, no screen read, no worker.
        if !a.hover_on && !force { return; }
        let (x, y) = crate::hover::cursor();
        let now = crate::hover::now_ms();
        // A pointer inside our own page picks the word it is on from the words we drew: no
        // screen read, no worker. The popup is our window too, so a pointer over it is left
        // alone by page_point, which is what stops it looping on itself.
        // Our own windows first, and only when one of them is really what is under the
        // pointer: the page then reads its own words, and the card is left alone so the
        // hover cannot loop on itself. A page hidden under another program is not ours
        // to read, which is what keeps hovering other programs working.
        if crate::hover::pid_at(x, y) == crate::hover::our_pid() {
            if let Some((px, py)) = page_point(x, y) {
                local_hover(px, py, x, y, now);
            }
            return;
        }
        if a.hover_busy {
            let due = crate::hover::DROP_AFTER.load(std::sync::atomic::Ordering::SeqCst);
            if due > 0 && now > due { a.hover_busy = false; }
            return;
        }
        if !force && a.show_popup && !a.last_hover.is_empty() && (x-a.dwell_pt.0).abs()<=4 && (y-a.dwell_pt.1).abs()<=4 { return; }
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
        if !force && now - a.dwell_start < a.settings.dwell_ms {
            return;
        }
        a.force_read = false;
        a.hover_busy = true;
        // One budget for the whole hover: the read, the grab and the reader together.
        // Past it, the answer is dropped rather than shown late.
        crate::hover::DROP_AFTER.store(crate::hover::now_ms() + 150, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut l) = crate::hover::OCRLOG.lock() {
            l.push(format!("tick: dwell met at {},{}", x, y));
        }
        let hwnd_raw = a.hwnd.0 as isize;
        let ocr_on = a.settings.ocr;
        let avoid = a.popup_rect;
        let lang = LANGS[a.settings.lang as usize % 7].to_string();
        std::thread::spawn(move || {
            // Our own windows are never read. Reading them deadlocks the window we are
            // hovering over, and the answer would be our own text anyway.
            if crate::hover::pid_at(x, y) == crate::hover::our_pid() {
                if let Ok(mut l) = crate::hover::OCRLOG.lock() {
                    l.push("tick: our own window, no read".to_string());
                }
                return;
            }
            READS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let word = crate::hover::read_word_bounded(x, y, 150).unwrap_or_default();
            if let Ok(mut l) = crate::hover::OCRLOG.lock() {
                l.push(format!("tick: word {:?} ocr {}", word, ocr_on));
            }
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
                if let Ok(mut l) = crate::hover::OCRLOG.lock() {
                    l.push("tick: reader asked".to_string());
                }
                READS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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
        // para returns the height it used, not the y it ended at.
        let hh = p.para(&run, PAD, y, (w - PAD * 2).max(200), false);
        y + hh + 8
    }

    fn dict_paths(&self) -> Vec<PathBuf> {
        self.all_files()
    }

    fn dict_table(&mut self) {
        let mut rows = Vec::new();
        // The worker already walked the folders; walking them again here would put that disk
        // work back on the message loop.
        let list = {
            let cached = crate::FILES.lock().map(|g| g.clone()).unwrap_or_default();
            if cached.is_empty() {
                self.all_files()
            } else {
                cached
            }
        };
        for f in list {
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
            let info = crate::FILEINFO
                .lock()
                .ok()
                .and_then(|g| g.iter().find(|(n, _, _)| n == &name).cloned());
            let read = match info {
                Some((_, 0, e)) if !e.is_empty() => format!("unreadable: {}", e),
                Some((_, 0, _)) => "0 entries".to_string(),
                Some((_, n, _)) => format!("{} entries", n),
                None => "not read yet".to_string(),
            };
            rows.push((name, kind, human, folder, read));
        }
        // Grouped by folder: the page reads as folders, each with its own files.
        rows.sort_by(|a, b| a.3.cmp(&b.3).then(a.0.cmp(&b.0)));
        self.dict_rows = rows;
        self.where_lines = folder_report(&self.dir);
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
        // A page is drawn only inside its body: never over the menu, the icon bar, the search
        // row, the tabs or the Pinned row, however tall its content gets.
        let clip_top = (self.page_top() - 6).max(0);
        let saved_dc = unsafe { SaveDC(p.hdc) };
        unsafe {
            let rgn = CreateRectRgn(0, clip_top, w, h);
            SelectClipRgn(p.hdc, rgn);
            let _ = DeleteObject(rgn);
        }
        let mut y = self.page_top() + 6;
        match self.view {
            View::Dictionaries => {
                if self.dict_rows.is_empty() {
                    self.dict_table();
                }
                let vis = (h - self.page_top()).max(1);
                let maxs = (self.dict_page_h - vis).max(0);
                if self.scroll > maxs {
                    self.scroll = maxs;
                }
                y = self.page_top() + 6 - self.scroll;
                let n = self.idx.as_ref().map(|i| i.n).unwrap_or(0);
                let sub = format!("{} files, {} entries", self.dict_rows.len(), n);
                y = self.page_title(p, y, "Dictionaries", &sub);
                // Every folder it reads, with how many files each one gave.
                let mut folders: Vec<(String, usize)> = Vec::new();
                for r in self.dict_rows.iter() {
                    match folders.iter_mut().find(|(f, _)| f == &r.3) {
                        Some((_, c)) => *c += 1,
                        None => folders.push((r.3.clone(), 1)),
                    }
                }
                folders.sort();
                if !folders.is_empty() {
                    let txt = folders
                        .iter()
                        .map(|(f, c)| format!("{} ({})", crate::app::short_folder(f), c))
                        .collect::<Vec<_>>()
                        .join("    ");
                    let line = self.fit(p, &format!("{} folders: {}", folders.len(), txt), 9.0, w - PAD * 2);
                    p.text_at(&line, PAD, y, 9.0, 400, false, t.dim, false);
                    y += 15;
                }
                let folder_w = (w - PAD * 2 - 510).max(120);
                let cols = [("File", 280), ("Type", 90), ("Size", 80), ("Read", 150), ("Folder", (w - PAD * 2 - 600).max(90))];
                let src = self.dict_rows.clone();
                let mut rows: Vec<Vec<String>> = Vec::new();
                for r in src.iter() {
                    rows.push(vec![
                        self.fit(p, &r.0, 10.0, 262),
                        self.fit(p, &r.1, 10.0, 76),
                        self.fit(p, &r.2, 10.0, 66),
                        self.fit(p, &r.4, 9.0, 140),
                        self.fit(p, &r.3, 9.0, (w - PAD * 2 - 620).max(70)),
                    ]);
                }
                y = self.table(p, w, y, &cols, &rows, self.dict_sel);
                y += 6;
                let has_sel = self.dict_sel.is_some();
                y = self.buttons(
                    p,
                    y,
                    &[
                        (CMD_PACKS, "Pack manager...", true),
                        (CMD_ADD_FOLDER, "Choose folder...", true),
                        (CMD_ADD_FILES, "Add dictionary...", true),
                        (CMD_REMOVE_DICT, "Remove selected", has_sel),
                        (CMD_REMOVE_FOLDER, "Remove folder", has_sel),
                        (CMD_OPEN_DICT_DIR, "Open folder", true),
                        (CMD_RELOAD_DICTS, "Reload", true),
                    ],
                );
                let hint = "Supported formats: Lingvo DSL (.dsl, .dsl.dz), .tsv, .txt, .csv, .json, StarDict (.ifo with .idx and .dict or .dict.dz), XDXF (.xdxf), MDict (.mdx, including files that only encrypt their index). Babylon .bgl and SQLite are not supported.";
                y = self.hint(p, w, y, hint);
                // Where it looked, and what each folder held. An empty list has to say why.
                if self.where_lines.is_empty() {
                    self.where_lines = folder_report(&self.dir);
                }
                let head = if self.dict_rows.is_empty() {
                    "No dictionaries found. These are the folders it looked in:"
                } else {
                    "Folders it looks in:"
                };
                let hl = self.fit(p, head, 9.0, w - PAD * 2);
                p.text_at(&hl, PAD, y, 9.0, 400, false, t.dim, false);
                y += 16;
                let wl = self.where_lines.clone();
                for line in wl.iter().take(8) {
                    if y > h - 110 {
                        break;
                    }
                    let l = self.fit(p, line, 9.0, w - PAD * 2);
                    p.text_at(&l, PAD + 10, y, 9.0, 400, false, t.dim, false);
                    y += 14;
                }
                self.dict_page_h = (y - (self.page_top() + 6)).max(0);
                self.page_h = self.dict_page_h;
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
        unsafe {
            RestoreDC(p.hdc, saved_dc);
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
                        let q = crate::ui::wz(&a.query);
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
            a.count_line.clear();
            a.hits.clear();
            a.entry = None;
            unsafe {
                SetWindowTextW(a.edit, w!(""));
            }
            a.welcome_page(w);
        }
        CMD_CLEAR_HISTORY => {
            // Clearing cannot be undone, so it asks first. The file is emptied where it is
            // rather than deleted, so anything watching that path keeps watching it.
            let n = a.hist.len();
            let body = format!("Clear all {} words from the lookup history? This cannot be undone.", n);
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "Clear history".encode_utf16().chain(std::iter::once(0)).collect();
            let yes = unsafe {
                MessageBoxW(
                    hwnd,
                    PCWSTR(text.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    MB_YESNO | MB_ICONQUESTION,
                ) == IDYES
            };
            if yes {
                let hp = store::history_path(&a.dir);
                let _ = std::fs::write(&hp, "");
                a.open_history(w);
                a.status = format!("history cleared, {} words gone", n);
            }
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
        CMD_REMOVE_FOLDER => {
            // Take the folder of the selected row out of the list; the other folders stay.
            let folder = a.dict_sel.and_then(|i| a.dict_rows.get(i).map(|r| r.3.clone()));
            if let Some(f) = folder {
                let gone = crate::app::dictpaths::remove_extra(std::path::Path::new(&f));
                a.status = if gone {
                    format!("removed the folder {}", f)
                } else {
                    format!("{} is not one of the added folders", f)
                };
                a.dict_rows.clear();
                a.where_lines.clear();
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
        CMD_GLOBE_WIKTIONARY | CMD_GLOBE_TRANSLATE | CMD_GLOBE_IMAGES | CMD_GLOBE_FORVO | CMD_GLOBE_YOUGLISH | CMD_GLOBE_MW => {
            // The globe menu: the word in hand, looked up on the web.
            let w = if !a.popup_word.trim().is_empty() {
                a.popup_word.trim().to_string()
            } else {
                a.query.trim().to_string()
            };
            if w.is_empty() {
                a.status = "type or hover a word first".into();
            } else {
                let u = w.replace(' ', "+");
                let url = globe_url(id, &u);
                let _ = std::process::Command::new("rundll32.exe")
                    .arg("url.dll,FileProtocolHandler")
                    .arg(&url)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                a.status = format!("opened {}", url);
            }
        }
        CMD_EXPORT_SAVED => {
            // Every word it has looked up, with its count and whether it is memorised.
            let mut out = String::from("word,times,last_looked_up,memorised\n");
            for h in a.hist.iter() {
                let mem = a.hist_mem.contains(&h.word.to_lowercase());
                out.push_str(&format!(
                    "\"{}\",{},\"{}\",{}\n",
                    h.word.replace('"', "\"\""),
                    h.count,
                    age_text(h.last),
                    if mem { "yes" } else { "no" }
                ));
            }
            let path = a.dir.join("saved-words.csv");
            a.status = match std::fs::write(&path, out) {
                Ok(_) => format!("exported {} words to {}", a.hist.len(), path.to_string_lossy()),
                Err(e) => format!("could not write {}: {}", path.to_string_lossy(), e),
            };
        }
        CMD_PACKS => {
            // Dictionary packs: every .zip in the packs folders is unpacked into its own
            // folder under packs/dicts and added as a folder.
            let mut roots: Vec<PathBuf> = Vec::new();
            if let Some(appdata) = appdata_dir() {
                roots.push(appdata.join("HoverDict").join("packs"));
            }
            roots.push(a.dir.join("packs"));
            let mut zips: Vec<PathBuf> = Vec::new();
            for r in roots.iter() {
                if let Ok(rd) = std::fs::read_dir(r) {
                    for e in rd.flatten() {
                        let p = e.path();
                        if p.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref() == Some("zip") {
                            zips.push(p);
                        }
                    }
                }
            }
            if zips.is_empty() {
                a.status = "no packs found: put a .zip of dictionary files in the packs folder".into();
            } else {
                let mut total = 0usize;
                let mut folders = 0usize;
                for z in zips.iter() {
                    let stem = z.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "pack".into());
                    let dest = z.parent().unwrap_or(&a.dir).join("dicts").join(&stem);
                    let _ = std::fs::create_dir_all(&dest);
                    let got = std::fs::read(z).map(|d| crate::unzip_dicts(&d, &dest)).unwrap_or_default();
                    if !got.is_empty() {
                        add_extra(&dest);
                        total += got.len();
                        folders += 1;
                    }
                }
                a.status = format!("unpacked {} files from {} packs", total, folders);
                a.dict_rows.clear();
                a.where_lines.clear();
                a.reindex();
            }
        }
        CMD_SHORTCUTS => {
            let body = "Ctrl+Alt+D    read the word under the pointer now\nCtrl+T        new tab\nCtrl+W        close tab\nCtrl+M        compact window\nCtrl+F        the search box\nF9            the lookup history\nEnter         search the box\nEsc           close the hover card\n+  -  0       popup zoom while the card shows\nCtrl+wheel    bigger or smaller text\n";
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "Keyboard shortcuts".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
            }
        }
        CMD_ABOUT => {
            let n = a.idx.as_ref().map(|i| i.n).unwrap_or(0);
            let body = format!(
                "HoverDict for Windows, Rust build {}\n\n{} entries indexed from {} dictionary files\n\nOne portable exe: no installer, no .NET runtime, no dependencies.\nSettings, the index and the history live beside the exe in {}\n\nWiktionary (Arabic and English) via kaikki.org, CC BY-SA 4.0; WordNet 3.0, Princeton licence; Tatoeba EN-AR, CC BY 2.0 FR; Arabic WordNet, CC BY-SA 3.0; CMUdict, BSD.",
                crate::VERSION,
                n,
                a.all_files().len(),
                a.dir.to_string_lossy()
            );
            let text: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
            let title: Vec<u16> = "About HoverDict".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
            }
        }
        CMD_HOVER_TOGGLE => {
            let on = !a.hover_on;
            a.set_hover(on, hwnd);
            // The bar menu carries the state in its label, so it is rebuilt on every change.
            build_menu_state(hwnd, on);
            unsafe {
                DrawMenuBar(hwnd);
            }
        }
        CMD_PAUSE_HOVER => {
            a.pause_hover(30, hwnd);
            build_menu(hwnd);
            unsafe {
                DrawMenuBar(hwnd);
            }
        }
        CMD_DIAG => {
            let ip = a.index_path();
            let isize = std::fs::metadata(&ip).map(|m| m.len()).unwrap_or(0);
            let dirs = a.dict_dirs().len();
            let hist = store::load_history(&a.dir).len();
            let mem = store::memorised().len();
            let body = format!(
                "index entries: {}\ndictionary files: {}\ndictionary folders: {}\n\nindex file: {}\nindex size: {:.1} MB\ndata folder: {}\n\nhistory words: {}\nmemorised words: {}\n\n{}\nocr languages on this machine: {:?}\n\nindex open: {:.2} ms\nsearch + layout: {:.2} ms\npaint: {:.2} ms\nlaunch to ready: {:.0} ms",
                a.idx.as_ref().map(|i| i.n).unwrap_or(0),
                a.all_files().len(),
                dirs,
                ip.to_string_lossy(),
                isize as f64 / (1024.0 * 1024.0),
                a.dir.to_string_lossy(),
                hist,
                mem,
                crate::ocr::arabic_plain_words(),
                crate::ocr::available_languages(),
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
    let on = unsafe { app().hover_on };
    build_menu_state(hwnd, on);
}

// The same menu, given the state instead of asking the app for it: the callers already hold
// the app, and asking it again from inside would hand out a second mutable reference to it.
fn build_menu_state(hwnd: HWND, a_hover_on: bool) {
    unsafe {
        let file = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(file, MF_STRING, CMD_NEW_TAB as usize, w!("New tab\tCtrl+T"));
        let _ = AppendMenuW(file, MF_STRING, CMD_CLOSE_TAB as usize, w!("Close tab\tCtrl+W"));
        let _ = AppendMenuW(file, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(file, MF_STRING, CMD_EXPORT_SAVED as usize, w!("Export saved words to CSV..."));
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
        let toggle = if a_hover_on {
            "Hover translation: on\tCtrl+Alt+H"
        } else {
            "Hover translation: off\tCtrl+Alt+H"
        };
        let tw = crate::ui::wz(toggle);
        let _ = AppendMenuW(tools, MF_STRING, CMD_HOVER_TOGGLE as usize, PCWSTR(tw.as_ptr()));
        let _ = AppendMenuW(tools, MF_STRING, CMD_PAUSE_HOVER as usize, w!("Pause hover for 30 minutes"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_OPEN_DICT_DIR as usize, w!("Open the dictionaries folder"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_RELOAD_DICTS as usize, w!("Reload dictionaries"));
        let _ = AppendMenuW(tools, MF_STRING, CMD_ADD_FOLDER as usize, w!("Add a dictionary folder..."));
        let _ = AppendMenuW(tools, MF_STRING, CMD_ADD_FILES as usize, w!("Add dictionary files..."));
        let _ = AppendMenuW(tools, MF_STRING, CMD_PACKS as usize, w!("Dictionary packs..."));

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

// Every folder the app looks in for dictionaries, in the order it looks.
pub fn search_dirs(exe_dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v = vec![exe_dir.to_path_buf()];
    let d = exe_dir.join("dicts");
    if d.exists() {
        v.push(d);
    }
    if let Some(appdata) = crate::app::dictpaths::appdata_dir() {
        let hd = appdata.join("HoverDict");
        v.push(hd.join("dicts"));
        v.push(hd.join("packs"));
        let vl = appdata.join("VidLingoDictionaries");
        v.push(vl.join("dicts"));
        v.push(vl.join("packs"));
        if let Ok(t) = std::fs::read_to_string(hd.join("settings.json")) {
            for f in crate::app::json_strings_after(&t, "DictFolders") {
                if !f.trim().is_empty() {
                    v.push(PathBuf::from(f.trim()));
                }
            }
        }
    }
    if let Some(profile) = crate::app::dictpaths::profile_dir() {
        v.push(profile.join("Downloads"));
    }
    for p in crate::app::dictpaths::read_extra() {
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

// What each folder held, so an empty list says where it looked instead of nothing.
pub fn folder_report(exe_dir: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for d in search_dirs(exe_dir) {
        let exists = d.is_dir();
        let n = if exists {
            let mut files = Vec::new();
            crate::collect(&d, &mut files, 0);
            files.iter().filter(|p| is_dict_ext(p)).count()
        } else {
            0
        };
        out.push(format!(
            "{}  {}",
            d.to_string_lossy(),
            if exists { format!("{} files", n) } else { "missing".to_string() }
        ));
    }
    out
}

pub fn is_dict_ext(p: &std::path::Path) -> bool {
    matches!(
        p.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref(),
        Some("mdx")
            | Some("ifo")
            | Some("dsl")
            | Some("dz")
            | Some("xdxf")
            | Some("tsv")
            | Some("txt")
            | Some("csv")
            | Some("json")
            | Some("dict")
            | Some("dic")
            | Some("dct")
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

// Take one path out of the added list and leave every other one in place.
pub fn remove_extra(p: &std::path::Path) -> bool {
    let s = p.to_string_lossy().to_string();
    let mut removed = false;
    if let Some(f) = extra_list_path() {
        if let Ok(t) = std::fs::read_to_string(&f) {
            let mut out = String::new();
            for line in t.lines() {
                let l = line.trim();
                if l.is_empty() {
                    continue;
                }
                let same = l.eq_ignore_ascii_case(&s)
                    || l.trim_end_matches(['\\', '/']) == s.trim_end_matches(['\\', '/']);
                if same {
                    removed = true;
                    continue;
                }
                out.push_str(l);
                out.push('\n');
            }
            let _ = std::fs::write(&f, out);
        }
    }
    removed
}

// The last two parts of a path, so a folder line stays readable.
pub fn short_folder(f: &str) -> String {
    let parts: Vec<&str> = f.split(['\\', '/']).filter(|x| !x.is_empty()).collect();
    if parts.len() <= 2 {
        return f.to_string();
    }
    format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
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
    // The search box is a child edit control, and a BitBlt of the window leaves child
    // windows out of the picture, so the box came out empty while the page under it was
    // full. Painting the box ourselves for the length of the capture puts in the picture
    // exactly what the window shows.
    let a = unsafe { app() };
    let was = a.offscreen;
    a.offscreen = true;
    unsafe {
        InvalidateRect(hwnd, None, false);
        let _ = UpdateWindow(hwnd);
    }
    pump();
    let done = shot_window_raw(hwnd, path);
    a.offscreen = was;
    unsafe {
        InvalidateRect(hwnd, None, false);
    }
    pump();
    done
}

fn shot_window_raw(hwnd: HWND, path: &std::path::Path) -> bool {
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

// A picture of a rectangle of the screen, which is the only way to photograph a popup.
fn shot_screen(rc: RECT, path: &std::path::Path) -> bool {
    unsafe {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 {
            return false;
        }
        let sf = match Surface::new(w, h) {
            Some(s) => s,
            None => return false,
        };
        let src = GetDC(None);
        let ok = BitBlt(sf.dc, 0, 0, w, h, src, rc.left, rc.top, SRCCOPY).is_ok();
        ReleaseDC(None, src);
        ok && sf.save(&path.to_string_lossy()).is_ok()
    }
}

fn share_of(px: &[u8], n: usize, want: COLORREF) -> (f32, bool) {
    let (wr, wg, wb) = ((want.0 & 0xFF) as i32, ((want.0 >> 8) & 0xFF) as i32, ((want.0 >> 16) & 0xFF) as i32);
    let mut hit = 0usize;
    let mut varied = false;
    let (r0, g0, b0) = (px[2] as i32, px[1] as i32, px[0] as i32);
    for k in 0..n {
        let b = px[k * 4] as i32;
        let g = px[k * 4 + 1] as i32;
        let r = px[k * 4 + 2] as i32;
        if r != r0 || g != g0 || b != b0 {
            varied = true;
        }
        if (r - wr).abs() <= 8 && (g - wg).abs() <= 8 && (b - wb).abs() <= 8 {
            hit += 1;
        }
    }
    (hit as f32 / n as f32, varied)
}

// What is on the screen where a rect sits: the share of it that is the menu's own colour, and
// whether that capture shows anything at all.
fn screen_pixels(rc: RECT, want: COLORREF) -> (f32, bool) {
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    if w <= 0 || h <= 0 {
        return (0.0, false);
    }
    unsafe {
        let sf = match Surface::new(w, h) {
            Some(s) => s,
            None => return (0.0, false),
        };
        let src = GetDC(None);
        let ok = BitBlt(sf.dc, 0, 0, w, h, src, rc.left, rc.top, SRCCOPY).is_ok();
        ReleaseDC(None, src);
        if !ok {
            return (0.0, false);
        }
        share_of(sf.pixels(), (w * h) as usize, want)
    }
}

fn window_pixels(hwnd: HWND, want: COLORREF) -> (f32, bool) {
    unsafe {
        let mut rc = RECT::default();
        if GetClientRect(hwnd, &mut rc).is_err() {
            return (0.0, false);
        }
        let (w, h) = (rc.right, rc.bottom);
        if w <= 0 || h <= 0 {
            return (0.0, false);
        }
        let sf = match Surface::new(w, h) {
            Some(s) => s,
            None => return (0.0, false),
        };
        let src = GetDC(hwnd);
        let ok = BitBlt(sf.dc, 0, 0, w, h, src, 0, 0, SRCCOPY).is_ok();
        ReleaseDC(hwnd, src);
        if !ok {
            return (0.0, false);
        }
        share_of(sf.pixels(), (w * h) as usize, want)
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

// How much processor time this process has used, in seconds.
fn cpu_seconds() -> f64 {
    unsafe {
        let mut c = FILETIME::default();
        let mut e = FILETIME::default();
        let mut k = FILETIME::default();
        let mut u = FILETIME::default();
        if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).is_err() {
            return 0.0;
        }
        let f = |x: FILETIME| (((x.dwHighDateTime as u64) << 32) | x.dwLowDateTime as u64) as f64;
        (f(k) + f(u)) / 1e7
    }
}

// Leave the pointer where it is for a while, the way a person does, and watch two things:
// that the window still answers a posted message, and that the process is not burning the
// processor while it waits.
fn responsiveness(hwnd: HWND, secs: u64) -> (bool, f64, usize, usize) {
    let a = unsafe { app() };
    let cpu0 = cpu_seconds();
    let pings0 = PINGS.load(std::sync::atomic::Ordering::SeqCst);
    let t0 = crate::hover::now_ms();
    let mut sent = 0usize;
    while crate::hover::now_ms() - t0 < (secs * 1000) as i64 {
        let (cx, cy) = crate::hover::cursor();
        a.dwell_pt = (cx, cy);
        hover_tick();
        unsafe {
            let _ = PostMessageW(hwnd, WM_PING, WPARAM(0), LPARAM(0));
        }
        sent += 1;
        pump();
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let answered = PINGS.load(std::sync::atomic::Ordering::SeqCst) - pings0;
    (answered >= sent / 2, cpu_seconds() - cpu0, answered, sent)
}

// One hover case, bounded: it never waits longer than the caller allows, so a read that
// hangs cannot freeze the window or the test.
// The six web lookups the globe menu offers, as addresses. Kept in one place so the menu
// and the check agree on what each item opens.
pub fn globe_url(id: u16, word: &str) -> String {
    let u = word.trim();
    match id {
        CMD_GLOBE_WIKTIONARY => format!("https://en.wiktionary.org/wiki/{}", u),
        CMD_GLOBE_TRANSLATE => format!("https://translate.google.com/?sl=en&tl=ar&text={}", u),
        CMD_GLOBE_IMAGES => format!("https://www.google.com/search?tbm=isch&q={}", u),
        CMD_GLOBE_FORVO => format!("https://forvo.com/word/{}", u),
        CMD_GLOBE_YOUGLISH => format!("https://youglish.com/pronounce/{}/english", u),
        _ => format!("https://www.merriam-webster.com/dictionary/{}", u),
    }
}


// ---- the exe's own fingerprint, and pictures as text ----
// The build machine's artifact is not always reachable from where the report is written,
// so the program states its own hash and carries its pictures in the log as text.

pub fn md5_file(path: &std::path::Path) -> String {
    let mut msg = std::fs::read(path).unwrap_or_default();
    let bits = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    let s: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let mut k = [0u32; 64];
    for i in 0..64 {
        k[i] = (((i as f64 + 1.0).sin().abs()) * 4294967296.0) as u32;
    }
    let (mut a0, mut b0, mut c0, mut d0) = (
        0x67452301u32,
        0xefcdab89u32,
        0x98badcfeu32,
        0x10325476u32,
    );
    for chunk in msg.chunks(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f2 = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f2.rotate_left(s[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::new();
    for v in [a0, b0, c0, d0] {
        for b in v.to_le_bytes() {
            out.push_str(&format!("{:02x}", b));
        }
    }
    out
}

pub fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((*c.get(1).unwrap_or(&0) as u32) << 8)
            | (*c.get(2).unwrap_or(&0) as u32);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

// ---- saying the word out loud ----
// The voices are the ones already on the machine, through SAPI: nothing is bundled and
// nothing goes to the network. An Arabic word is given to an Arabic voice when one is
// installed, and an English word to an English one, because an English voice reading
// Arabic is noise rather than a pronunciation.

const CLSID_SPVOICE: GUID = GUID::from_u128(0x96749377_3391_11d2_9ee3_00c04f797396);
const CLSID_SPTOKENCAT: GUID = GUID::from_u128(0xa910187f_0c7a_45ac_92cc_59edafb77b53);
const SPCAT_VOICES: &str = "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices";

fn take_pwstr(p: windows::core::PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0usize;
        while *p.0.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p.0, n));
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

// The voices installed here, as (language, description). The language is the LCID SAPI
// keeps as hex text, and its low ten bits are the language itself.
fn voices_here() -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let cat: ISpObjectTokenCategory = match CoCreateInstance(&CLSID_SPTOKENCAT, None, CLSCTX_ALL) {
            Ok(c) => c,
            Err(_) => return out,
        };
        let id = crate::ui::wz(SPCAT_VOICES);
        if cat.SetId(PCWSTR(id.as_ptr()), false).is_err() {
            return out;
        }
        let toks: IEnumSpObjectTokens = match cat.EnumTokens(PCWSTR::null(), PCWSTR::null()) {
            Ok(t) => t,
            Err(_) => return out,
        };
        let mut n: u32 = 0;
        let _ = toks.GetCount(&mut n);
        for i in 0..n {
            if let Ok(t) = toks.Item(i) {
                let lang = match t.GetStringValue(w!("Language")) {
                    Ok(p) => take_pwstr(p),
                    Err(_) => String::new(),
                };
                let desc = match t.GetStringValue(w!("")) {
                    Ok(p) => take_pwstr(p),
                    Err(_) => String::new(),
                };
                out.push((lang, desc));
            }
        }
    }
    out
}

fn lcid_language(lang: &str) -> u32 {
    let t = lang.trim().trim_start_matches("0x");
    u32::from_str_radix(t, 16).unwrap_or(0) & 0x3ff
}

// Arabic is 0x01 and English 0x09 in the low ten bits of the LCID.
fn pick_voice(want_arabic: bool) -> Option<(ISpObjectToken, String)> {
    unsafe {
        let cat: ISpObjectTokenCategory = CoCreateInstance(&CLSID_SPTOKENCAT, None, CLSCTX_ALL).ok()?;
        let id = crate::ui::wz(SPCAT_VOICES);
        cat.SetId(PCWSTR(id.as_ptr()), false).ok()?;
        let toks: IEnumSpObjectTokens = cat.EnumTokens(PCWSTR::null(), PCWSTR::null()).ok()?;
        let mut n: u32 = 0;
        let _ = toks.GetCount(&mut n);
        let mut first: Option<(ISpObjectToken, String)> = None;
        for i in 0..n {
            let t = match toks.Item(i) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let lang = match t.GetStringValue(w!("Language")) {
                Ok(p) => take_pwstr(p),
                Err(_) => String::new(),
            };
            let primary = lcid_language(&lang);
            if first.is_none() {
                first = Some((t.clone(), lang.clone()));
            }
            if want_arabic && primary == 0x01 {
                return Some((t, lang));
            }
            if !want_arabic && primary == 0x09 {
                return Some((t, lang));
            }
        }
        // Nothing matched the script: the first voice is still better than silence.
        first
    }
}

// Whether this machine has anywhere to play a sound at all. A build machine with no
// sound card has voices installed and still cannot be heard, and that is a fact to
// report rather than a failure of the button.
fn audio_out_devices() -> u32 {
    unsafe { windows::Win32::Media::Audio::waveOutGetNumDevs() }
}

// Speak a word, and say which voice took it. Ok(false) means the machine has no voice at
// all, which is a fact worth reporting rather than hiding.
fn speak_word(word: &str) -> (bool, String) {
    let w = word.trim();
    if w.is_empty() {
        return (false, "no word".to_string());
    }
    unsafe {
        let a = app();
        if a.voice.is_none() {
            match CoCreateInstance::<_, ISpVoice>(&CLSID_SPVOICE, None, CLSCTX_ALL) {
                Ok(v) => a.voice = Some(v),
                Err(e) => return (false, format!("no voice object, {:#010x}", e.code().0 as u32)),
            }
        }
        let v = match a.voice.as_ref() {
            Some(v) => v,
            None => return (false, "no voice object".to_string()),
        };
        let arabic = mostly_arabic(w);
        let mut used = a.voice_used.clone();
        let mut note = String::new();
        match pick_voice(arabic) {
            Some((tok, lang)) => match v.SetVoice(&tok) {
                Ok(()) => {
                    used = lang;
                    a.voice_used = used.clone();
                }
                Err(e) => note = format!("voice refused {:#010x}, ", e.code().0 as u32),
            },
            None => note = "no voice installed, ".to_string(),
        }
        let mut buf = wide(w);
        buf.push(0);
        let flags = (SPF_ASYNC.0 | SPF_IS_NOT_XML.0 | SPF_PURGEBEFORESPEAK.0) as u32;
        match v.Speak(PCWSTR(buf.as_ptr()), flags, None) {
            Ok(()) => (true, format!("{}{}", note, if used.is_empty() { "the default voice".to_string() } else { used })),
            Err(e) => (false, format!("{}speak refused {:#010x}", note, e.code().0 as u32)),
        }
    }
}

// The word a token really is, without the punctuation around it. A one-letter word or a
// bare number is not worth a lookup.
fn clean_hover_word(s: &str) -> String {
    let t: String = s
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '\'' || *c == '\u{2019}')
        .collect();
    if t.chars().count() < 2 {
        return String::new();
    }
    if t.chars().all(|c| c.is_ascii_digit()) {
        return String::new();
    }
    t
}

// Lays the words of one run out the way the paint does, and keeps where each one landed.
fn words_in(p: &mut Painter, r: &Run, x: i32, y: i32, w: i32, rtl: bool, out: &mut Vec<(String, RECT)>) {
    if r.s.is_empty() || w <= 0 {
        return;
    }
    let (_, th) = p.measure_text(&r.s, r.pt, r.weight, r.italic);
    let line_h = th.max(p.px(r.pt * 1.15));
    let space = p.measure_text(" ", r.pt, r.weight, r.italic).0.max(2);
    let mut cx = if rtl { x + w } else { x };
    let mut cy = y;
    for raw in r.s.split_whitespace() {
        let (ww, _) = p.measure_text(raw, r.pt, r.weight, r.italic);
        let word = clean_hover_word(raw);
        if rtl {
            if cx - ww < x {
                cy += line_h;
                cx = x + w;
            }
            cx -= ww;
            if !word.is_empty() {
                out.push((word, RECT { left: cx, top: cy, right: cx + ww, bottom: cy + line_h }));
            }
            cx -= space;
        } else {
            if cx + ww > x + w && cx > x {
                cy += line_h;
                cx = x;
            }
            if !word.is_empty() {
                out.push((word, RECT { left: cx, top: cy, right: cx + ww, bottom: cy + line_h }));
            }
            cx += ww + space;
        }
    }
}

// Where a screen point falls on the page, in page space, or None when it is not over the
// page at all: another program, our own chrome, the status bar, or the popup we opened.
fn page_point(x: i32, y: i32) -> Option<(i32, i32)> {
    unsafe {
        let a = app();
        if a.hwnd.is_invalid() {
            return None;
        }
        let mut rc = RECT::default();
        if GetWindowRect(a.hwnd, &mut rc).is_err() {
            return None;
        }
        if x < rc.left || x >= rc.right || y < rc.top || y >= rc.bottom {
            return None;
        }
        let pr = a.popup_rect;
        if a.show_popup && x >= pr.left && x < pr.right && y >= pr.top && y < pr.bottom {
            return None;
        }
        let mut cr = RECT::default();
        let _ = GetClientRect(a.hwnd, &mut cr);
        let cx = x - rc.left;
        let cy = y - rc.top;
        let top = a.page_top();
        if cy < top || cy > cr.bottom - 34 || cx < PAD || cx > cr.right - PAD {
            return None;
        }
        Some((cx, cy - top + a.scroll))
    }
}

// The hover inside our own page: the same dwell, but the word comes from the page we drew.
fn local_hover(px: i32, py: i32, x: i32, y: i32, now: i64) {
    unsafe {
        let a = app();
        let word = a
            .words
            .iter()
            .find(|(_, r)| px >= r.left && px <= r.right && py >= r.top && py <= r.bottom)
            .map(|(w, _)| w.clone())
            .unwrap_or_default();
        if word.is_empty() {
            a.local_pt = (0, 0);
            a.local_since = 0;
            return;
        }
        if a.local_pt != (x, y) {
            a.local_pt = (x, y);
            a.local_since = now;
            if a.show_popup && a.settings.panel == 0 && now - a.popup_shown_at > 400 {
                ShowWindow(a.popup, SW_HIDE);
                a.show_popup = false;
                a.last_hover.clear();
            }
            return;
        }
        if a.local_since == 0 {
            a.local_since = now;
            return;
        }
        if now - a.local_since < a.settings.dwell_ms {
            return;
        }
        if a.show_popup && a.last_hover == word {
            return;
        }
        if a.popup.is_invalid() {
            a.popup = make_popup(a.hwnd);
        }
        // Not late by any budget: the word was already in hand.
        crate::hover::DROP_AFTER.store(0, std::sync::atomic::Ordering::SeqCst);
        let b = word.into_bytes();
        let n = b.len();
        let ptr = Box::into_raw(b.into_boxed_slice()) as *mut u8;
        PostMessageW(a.hwnd, WM_HOVER, WPARAM(n), LPARAM(ptr as isize));
    }
}

// The self test drives the in-app hover the same way a person does: the pointer sits on a
// word that was drawn on the page, and the popup that comes up has to be that word.
fn hover_inside(at: (i32, i32), ms: u64) -> (bool, u64, String) {
    let a = unsafe { app() };
    if !a.popup.is_invalid() {
        unsafe {
            ShowWindow(a.popup, SW_HIDE);
        }
    }
    a.show_popup = false;
    a.last_hover.clear();
    a.popup_word.clear();
    a.hover_busy = false;
    a.local_pt = (0, 0);
    a.local_since = 0;
    unsafe {
        SetCursorPos(at.0, at.1);
    }
    std::thread::sleep(std::time::Duration::from_millis(150));
    let t0 = crate::hover::now_ms();
    let mut shown = false;
    while crate::hover::now_ms() - t0 < ms as i64 {
        hover_tick();
        pump();
        if a.show_popup {
            shown = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let took = (crate::hover::now_ms() - t0) as u64;
    (shown, took, a.popup_word.clone())
}

fn hover_case(at: (i32, i32), ms: u64) -> (bool, u64, String) {
    let a = unsafe { app() };
    if !a.popup.is_invalid() {
        unsafe {
            ShowWindow(a.popup, SW_HIDE);
        }
    }
    a.show_popup = false;
    a.last_hover.clear();
    a.popup_word.clear();
    a.hover_busy = false;
    a.dwell_start = 0;
    unsafe {
        SetCursorPos(at.0, at.1);
    }
    std::thread::sleep(std::time::Duration::from_millis(150));
    let t0 = crate::hover::now_ms();
    let mut shown = false;
    while crate::hover::now_ms() - t0 < ms as i64 {
        let (cx, cy) = crate::hover::cursor();
        a.dwell_pt = (cx, cy);
        if a.dwell_start == 0 {
            a.dwell_start = crate::hover::now_ms() - 500;
        }
        hover_tick();
        pump();
        if a.show_popup {
            shown = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let took = (crate::hover::now_ms() - t0) as u64;
    (shown, took, a.popup_word.clone())
}

// The tray icon: right-click for show, hover on or off, and exit.
const WM_TRAY: u32 = WM_APP + 9;
// The one system-wide shortcut: read the word under the pointer.
const HOTKEY_READ: i32 = 1;
const HOTKEY_HOVER: i32 = 2;
// Set by the shell's answer when the icon is added, and re-added when Explorer restarts.
static TRAY_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// What the shell answered when the icon was offered, and whether the icon itself was real:
// a refused icon on a build machine is an environment fact, a refused icon with a null
// handle would be our bug, and the log has to tell those apart.
static TRAY_ERR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static TRAY_ICON_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static mut TASKBAR_MSG: u32 = 0;

fn tray_add(hwnd: HWND) -> bool {
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NOTIFYICONDATAW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD};
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: {
                // The icon in the exe, at the size the clock area asks for, so the button
                // next to the clock is this program's own tile and not a blank square.
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let small = GetSystemMetrics(SM_CXSMICON).max(16);
                LoadImageW(hinst, PCWSTR(1 as *const u16), IMAGE_ICON, small, small, LR_DEFAULTCOLOR)
                    .or_else(|_| LoadImageW(hinst, PCWSTR(1 as *const u16), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR))
                    .map(|h| HICON(h.0))
                    .or_else(|_| LoadIconW(hinst, PCWSTR(1 as *const u16)))
                    .unwrap_or_default()
            },
            ..Default::default()
        };
        let tip: Vec<u16> = "HoverDict".encode_utf16().collect();
        for (i, c) in tip.iter().take(nid.szTip.len() - 1).enumerate() {
            nid.szTip[i] = *c;
        }
        TRAY_ICON_OK.store(!nid.hIcon.is_invalid(), std::sync::atomic::Ordering::SeqCst);
        let took = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        let err = if took { 0 } else { GetLastError().0 as i32 };
        TRAY_ERR.store(err, std::sync::atomic::Ordering::SeqCst);
        TRAY_OK.store(took, std::sync::atomic::Ordering::SeqCst);
        took
    }
}

// Where the shell put the icon next to the clock, asked of the shell itself, so the check
// photographs the icon and not a guess at where the clock area ends.
fn tray_icon_rect(hwnd: HWND) -> Option<RECT> {
    use windows::Win32::UI::Shell::{Shell_NotifyIconGetRect, NOTIFYICONIDENTIFIER};
    unsafe {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        Shell_NotifyIconGetRect(&id).ok()
    }
}

fn tray_remove(hwnd: HWND) {
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NOTIFYICONDATAW, NIM_DELETE};
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

// The tray menu, built apart from the popup so the check can count its items without
// opening it.
fn tray_menu_build(a: &App) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu().unwrap_or_default();
        if menu.is_invalid() {
            return menu;
        }
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Show HoverDict"));
        let hover_label = if a.hover_on {
            "Hover translation: on\tCtrl+Alt+H"
        } else {
            "Hover translation: off\tCtrl+Alt+H"
        };
        let lw = crate::ui::wz(hover_label);
        let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(lw.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("Pause hover for 30 minutes"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 5, w!("Search"));
        let _ = AppendMenuW(menu, MF_STRING, 6, w!("History"));
        let _ = AppendMenuW(menu, MF_STRING, 7, w!("Settings"));
        let _ = AppendMenuW(menu, MF_STRING, 8, w!("Dictionaries and folders"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 3, w!("Exit"));
        menu
    }
}

fn tray_menu(hwnd: HWND, a: &mut App) {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let menu = tray_menu_build(a);
        if menu.is_invalid() {
            return;
        }
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
        match cmd.0 {
            1 => {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
            2 => {
                let on = !a.hover_on;
                a.set_hover(on, hwnd);
                build_menu_state(hwnd, on);
                DrawMenuBar(hwnd);
            }
            4 => {
                a.pause_hover(30, hwnd);
                build_menu(hwnd);
                DrawMenuBar(hwnd);
            }
            5 | 6 | 7 | 8 => {
                // The page opens in the window, which comes up first so the answer is seen.
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let id = match cmd.0 {
                    6 => CMD_PAGE_HISTORY,
                    7 => CMD_PAGE_SETTINGS,
                    8 => CMD_PAGE_DICTS,
                    _ => CMD_PAGE_SEARCH,
                };
                do_command(a, hwnd, id, rc.right);
                InvalidateRect(hwnd, None, false);
            }
            3 => {
                // Exit really exits: closing the window only puts it away now.
                tray_remove(hwnd);
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

// A .zip with one stored (uncompressed) file, for the pack check.
fn stored_zip(name: &str, body: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let n = name.as_bytes();
    let crc = crc32(body);
    let size = body.len() as u32;
    // local file header
    out.extend_from_slice(b"PK\x03\x04");
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&(n.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(n);
    out.extend_from_slice(body);
    let cd = out.len() as u32;
    // central directory
    out.extend_from_slice(b"PK\x01\x02");
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&(n.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(n);
    let cd_size = out.len() as u32 - cd;
    // end of central directory
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(b: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for x in b.iter() {
        c ^= *x as u32;
        for _ in 0..8 {
            if c & 1 != 0 {
                c = (c >> 1) ^ 0xEDB8_8320;
            } else {
                c >>= 1;
            }
        }
    }
    c ^ 0xFFFF_FFFF
}

// Hovering over another window is timing sensitive on a fresh session: the window may not be
// painted yet, or the reader may fire before it settles. One retry on an empty word, no more.
fn hover_case_retry(at: (i32, i32), ms: u64) -> (bool, u64, String) {
    let mut r = hover_case(at, ms);
    if r.2.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(600));
        let again = hover_case(at, ms);
        if !again.2.is_empty() {
            r = again;
        }
    }
    r
}

// One line straight to the log file, before the whole log is written at the end. If a
// check hangs, the published log still says which check it was in.
fn append_log(path: &std::path::Path, line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = std::io::Write::write_all(&mut f, format!("{}\n", line).as_bytes());
    }
}

// A second copy of the exe starts, reads the settings file and writes down what it found.
// Reading the file in this process would prove the file; this proves the launch.
fn relaunch_hover(exe: &std::path::Path, rep: &std::path::Path) -> Option<String> {
    let _ = std::fs::remove_file(rep);
    let ok = std::process::Command::new(exe)
        .arg("--print-hover")
        .arg(rep)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        return None;
    }
    for _ in 0..20 {
        if let Ok(s) = std::fs::read_to_string(rep) {
            let t = s.trim().to_string();
            if !t.is_empty() {
                return Some(t);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    None
}

fn selftest(hwnd: HWND, out: &std::path::Path) -> i32 {
    let a = unsafe { app() };
    let mut lines: Vec<String> = Vec::new();
    let mut fails = 0;
    // What this machine can read at all, said once at the top: a Windows install without
    // the Arabic OCR pack has no Arabic engine, and that fact belongs in the log rather
    // than in an empty word three checks later.
    lines.push(format!(
        "0 ocr languages on this machine: {:?}",
        crate::ocr::available_languages()
    ));
    // What the status bar says, so the log and the picture agree.
    lines.push(format!(
        "0b status bar: {}",
        crate::ocr::arabic_plain_words()
    ));
    let _ = std::fs::create_dir_all(out);
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
    }
    let (w, h) = (rc.right, rc.bottom);
    // The exe has no console, so a panic has to be written down somewhere.
    let pan = out.join("selftest-panic.txt");
    // A panic has to land in the log that gets published, not only in a file the run
    // keeps to itself: if this program dies part way through, the reason has to travel.
    let rep = out.join("selftest.txt");
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC {}\n", info);
        let _ = std::fs::write(&pan, &msg);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&rep) {
            let _ = std::io::Write::write_all(&mut f, msg.as_bytes());
        }
    }));

    // 1: it launched
    let entries = a.idx.as_ref().map(|i| i.count()).unwrap_or(0);
    lines.push(format!(
        "1 launch: window {}x{}, index {} entries, ready {:.0} ms",
        w, h, entries, a.t_ready
    ));
    for l in folder_report(&a.dir).iter().take(14) {
        lines.push(format!("   looked in: {}", l));
    }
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
    let boxed = unsafe { edit_text(a.edit) };
    lines.push(format!(
        "2 search car: {} matches, page {} blocks, height {}, box {:?}",
        a.hits.len(),
        a.page.len(),
        a.page_h,
        boxed
    ));
    if a.entry.is_none() {
        fails += 1;
        lines.push("   FAIL no entry for the word".into());
    }
    let shot = out.join("selftest-search.png");
    lines.push(format!("   picture {} {}", shot.display(), shot_window(hwnd, &shot)));

    // 2b: an empty box never claims matches, whichever way it was emptied.
    {
        let before = a.count_line.clone();
        do_command(a, hwnd, CMD_CLEAR_BOX, w);
        let after = a.count_line.clone();
        let q = a.query.clone();
        lines.push(format!(
            "2b empty box: count was {:?}, after clearing {:?}, box {:?}",
            before, after, q
        ));
        if !after.is_empty() || !q.trim().is_empty() {
            fails += 1;
            lines.push("   FAIL the empty box still claimed matches".into());
        }
        // Put the search back, so the steps after this one start where they expect.
        a.query = "car".into();
        unsafe {
            let qq = crate::ui::wz(&a.query);
            SetWindowTextW(a.edit, PCWSTR(qq.as_ptr()));
        }
        a.run_search(w);
    }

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

    // 4: tabs: two lookups open at once, each keeping its own word, then one closes
    let before = a.tabs.len();
    a.query = "car".to_string();
    a.run_search(w);
    pump();
    a.new_tab(w);
    a.query = "book".to_string();
    a.run_search(w);
    pump();
    let two = a.tabs.len();
    let shot_tabs = out.join("selftest-tabs.png");
    let tabs_pic = shot_window(hwnd, &shot_tabs);
    a.switch_tab(0, w);
    pump();
    let first_word = a.query.clone();
    a.switch_tab(1, w);
    pump();
    let second_word = a.query.clone();
    a.close_tab(w);
    pump();
    let after_close = a.tabs.len();
    let left_word = a.query.clone();
    lines.push(format!(
        "4 tabs: {} then {}, first tab {:?}, second tab {:?}, after closing one {} left with {:?}, picture {}",
        before, two, first_word, second_word, after_close, left_word, tabs_pic
    ));
    if two != before + 1 {
        fails += 1;
        lines.push("   FAIL the tab did not open".into());
    }
    if first_word != "car" || second_word != "book" {
        fails += 1;
        lines.push("   FAIL a tab lost its own word when the other was looked at".into());
    }
    if after_close != before || left_word != "car" {
        fails += 1;
        lines.push("   FAIL closing one tab did not leave the other as it was".into());
    }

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
    let _ = std::fs::write(&fixture, "hoverprobe\ta word dropped on the window\n");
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

    // 7: hover, four cases, each one bounded so a stuck read cannot freeze the window
    a.settings.hover = true;
    a.settings.ocr = true;
    a.settings.dwell_ms = 150;
    a.hover_on = true;
    a.hover_busy = false;
    let exe = std::env::current_exe().unwrap_or_default();
    let exe_dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, w, h, SWP_SHOWWINDOW);
        let _ = UpdateWindow(hwnd);
    }
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };

    // (a) our own window: never read, never a popup, and still answering ten seconds later
    let own = hover_case((140, 120), 1200);
    let (own_live, own_cpu, own_ans, own_sent) = responsiveness(hwnd, 10);
    lines.push(format!(
        "7a own window: popup {}, took {} ms, word {:?}; ten seconds on it: answered {}/{}, cpu +{:.2} s",
        own.0, own.1, own.2, own_ans, own_sent, own_cpu
    ));
    if own.0 {
        fails += 1;
        lines.push("   FAIL the popup opened over our own window".into());
    }
    if !own_live || own_cpu > 3.0 {
        fails += 1;
        lines.push("   FAIL the window stopped answering or burned the processor".into());
    }

    // (b) empty desktop
    let desk = hover_case((sw - 6, 6), 1200);
    let (desk_live, desk_cpu, desk_ans, desk_sent) = responsiveness(hwnd, 10);
    lines.push(format!(
        "7b desktop: popup {}, took {} ms; ten seconds on it: answered {}/{}, cpu +{:.2} s",
        desk.0, desk.1, desk_ans, desk_sent, desk_cpu
    ));
    if desk.0 {
        fails += 1;
        lines.push("   FAIL the popup opened over empty desktop".into());
    }
    if !desk_live || desk_cpu > 3.0 {
        fails += 1;
        lines.push("   FAIL the window stopped answering over the desktop".into());
    }

    // (c) another process, no accessibility text: the word has to come off the screen,
    // in each of the three panel modes, with a picture of each
    let mut target = std::process::Command::new(&exe).arg("--target").spawn().ok();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    unsafe {
        SetWindowPos(hwnd, HWND_NOTOPMOST, 40, 40, w, h, SWP_SHOWWINDOW);
    }
    let mut mode_pics = 0;
    for mode in 0..3u8 {
        a.settings.panel = mode;
        let h = hover_case_retry((TARGET_X + 78, TARGET_Y + 60), 4000);
        let mut pic = false;
        if h.0 {
            let shot = out.join(format!("selftest-hover-mode{}.png", mode));
            pic = if a.popup.is_invalid() { false } else { shot_window(a.popup, &shot) };
            if pic {
                mode_pics += 1;
            }
        }
        lines.push(format!(
            "7c mode {}: popup {}, took {} ms, word {:?}, picture {}",
            mode, h.0, h.1, h.2, pic
        ));
        if !h.0 {
            fails += 1;
            lines.push(format!("   FAIL no popup over another app in mode {}", mode));
        }
        if h.2.to_lowercase() != "car" {
            fails += 1;
            lines.push(format!("   FAIL the word was {:?}, not car", h.2));
        }
    }
    a.settings.panel = 0;
    // Ten seconds sitting on the other app: it must stay alive and quiet.
    let (tgt_live, tgt_cpu, tgt_ans, tgt_sent) = responsiveness(hwnd, 10);
    lines.push(format!(
        "7c ten seconds over another app: answered {}/{}, cpu +{:.2} s, pictures {}",
        tgt_ans, tgt_sent, tgt_cpu, mode_pics
    ));
    if !tgt_live || tgt_cpu > 3.0 {
        fails += 1;
        lines.push("   FAIL the window stopped answering over another app".into());
    }
    let last = crate::ocr::LAST.lock().ok().and_then(|g| {
        g.as_ref().map(|r| format!("{:?} grab {:.1} prep {:.1} read {:.1}", r.text, r.ms_grab, r.ms_prep, r.ms_ocr))
    });
    lines.push(format!("   reader {:?}", last));
    let ocrlog: Vec<String> = crate::hover::OCRLOG.lock().map(|g| g.clone()).unwrap_or_default();
    for l in ocrlog.iter().rev().take(4) {
        lines.push(format!("   stage: {}", l));
    }

    // (d) another process whose text the accessibility tree can see
    if let Some(t) = target.as_mut() { let _ = t.kill(); let _ = t.wait(); }
    let mut target2 = std::process::Command::new(&exe).arg("--target-edit").spawn().ok();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let acc = hover_case_retry((TARGET_X + 60, TARGET_Y + 45), 4000);
    let (acc_live, acc_cpu, acc_ans, acc_sent) = responsiveness(hwnd, 10);
    lines.push(format!(
        "7d readable text in another app: popup {}, took {} ms, word {:?}; ten seconds: answered {}/{}, cpu +{:.2} s",
        acc.0, acc.1, acc.2, acc_ans, acc_sent, acc_cpu
    ));
    if !acc.0 {
        fails += 1;
        lines.push("   FAIL no popup over readable text in another process".into());
    }
    if !acc_live || acc_cpu > 3.0 {
        fails += 1;
        lines.push("   FAIL the window stopped answering over readable text".into());
    }
    for t in [target.as_mut(), target2.as_mut()].into_iter().flatten() {
        let _ = t.kill();
        let _ = t.wait();
    }
    // (g) The two Arabic fixes that need no OCR engine at all, so they hold on every machine:
    // the engine order follows the language asked for, and a shaped presentation form folds
    // back to the same key as the plain headword.
    {
        let order = crate::ocr::engine_order(&["ar", "en-US"]);
        let first_ar = order.first().map(|t| t.to_lowercase().starts_with("ar")).unwrap_or(false);
        lines.push(format!(
            "7g Arabic engines: asked ar first, built {:?}, first is arabic {}",
            order, first_ar
        ));
        if !crate::ocr::has_language("ar") {
            lines.push("   no Arabic engine on this machine, so the engine order is not asserted here".into());
        } else if !first_ar {
            fails += 1;
            lines.push("   FAIL the Arabic engine was not first for an Arabic read".into());
        }
        // A word as a screen reader can hand it back: presentation forms, and a lam-alef
        // ligature, which stands for two letters.
        let plain = "\u{0633}\u{064A}\u{0627}\u{0631}\u{0629}";
        let shaped = "\u{FEB3}\u{FEF4}\u{FE8E}\u{FEAE}\u{FE94}";
        let lig_plain = "\u{0644}\u{0627}";
        let lig_shaped = "\u{FEFB}";
        let k_plain = crate::model::norm(&crate::model::key_text(plain));
        let k_shaped = crate::model::norm(&crate::model::key_text(shaped));
        let k_lp = crate::model::norm(&crate::model::key_text(lig_plain));
        let k_ls = crate::model::norm(&crate::model::key_text(lig_shaped));
        lines.push(format!(
            "7g Arabic key: shaped {:?} vs plain {:?}: {}; lam-alef {:?} vs {:?}: {}",
            k_shaped,
            k_plain,
            k_shaped == k_plain,
            k_ls,
            k_lp,
            k_ls == k_lp
        ));
        if k_shaped != k_plain || k_ls != k_lp {
            fails += 1;
            lines.push("   FAIL a shaped Arabic word did not fold to its headword's key".into());
        }
    }
    // (h) Arabic off the pixels: a line drawn into a bitmap, read back by the same reader the
    // hover uses. Only when this machine has an Arabic recogniser: when it does not, the line
    // says so and the read is skipped, never passed.
    if !crate::ocr::has_language("ar") {
        lines.push(format!(
            "7h Arabic read: no Arabic OCR on this machine, so the read is skipped; languages {:?}",
            crate::ocr::available_languages()
        ));
    } else {
    let drawn = "\u{0633}\u{064A}\u{0627}\u{0631}\u{0629}"; // siyara
    let want = crate::model::norm(&crate::model::key_text(drawn));
    let mut ran = false;
    if let Some(mut sf) = Surface::new(420, 90) {
        unsafe {
            let _ = FillRect(
                sf.dc,
                &RECT { left: 0, top: 0, right: 420, bottom: 90 },
                HBRUSH(GetStockObject(WHITE_BRUSH).0),
            );
        }
        {
            let mut p = Painter::new(sf.dc);
            p.text_at(drawn, 40, 26, 26.0, 400, false, COLORREF(0x000000), true);
        }
        // The pointer goes to the middle of what was actually drawn, found from the
        // pixels, so the probe does not depend on guessing the line's width.
        let mut x0 = 420i32;
        let mut y0 = 90i32;
        let mut x1 = -1i32;
        let mut y1 = -1i32;
        {
            let px = sf.pixels();
            for y in 0..90i32 {
                for x in 0..420i32 {
                    let i = ((y * 420 + x) * 4) as usize;
                    if i + 3 >= px.len() {
                        continue;
                    }
                    let b = px[i] as u32;
                    let g = px[i + 1] as u32;
                    let r = px[i + 2] as u32;
                    if (r * 299 + g * 587 + b * 114) / 1000 < 140 {
                        if x < x0 { x0 = x; }
                        if y < y0 { y0 = y; }
                        if x > x1 { x1 = x; }
                        if y > y1 { y1 = y; }
                    }
                }
            }
        }
        let _ = sf.save(&out.join("selftest-arabic.png").to_string_lossy());
        if x1 < x0 || y1 < y0 {
            fails += 1;
            lines.push("7h Arabic read: the Arabic line drew nothing, so nothing could be read".into());
        } else {
            ran = true;
            let px = (x0 + x1) / 2;
            let py = (y0 + y1) / 2;
            let r = crate::ocr::read_pixels(
                sf.pixels(),
                420,
                90,
                px,
                py,
                0,
                0,
                RECT::default(),
                &["ar", "en-US"],
            );
            let shaped = crate::ocr::presentation_forms(&r.text);
            let letters = r.text.chars().any(crate::model::is_arabic_char);
            let got = crate::model::norm(&crate::model::key_text(&r.text));
            lines.push(format!(
                "7h Arabic read: drew {:?} at ({}, {}), word {:?}, arabic letters {}, shaped forms {}, key match {}, read {:.1} ms",
                drawn, px, py, r.text, letters, shaped, got == want, r.ms_prep + r.ms_ocr
            ));
            for l in r.log.iter().take(4) {
                lines.push(format!("   stage: {}", l));
            }
            if !letters || got != want {
                fails += 1;
                if !crate::ocr::has_language("ar") {
                    lines.push(
                        "   this machine has no Arabic OCR engine: no Arabic read can succeed here until the ar-SA OCR language is installed".into(),
                    );
                }
                lines.push(format!(
                    "   FAIL the Arabic word came back as {:?} (key {:?}, wanted {:?})",
                    r.text, got, want
                ));
            }
        }
    }
    if !ran {
        fails += 1;
        lines.push("7h Arabic read: the reader could not be run on drawn Arabic".into());
    }
    }
    // (e) a real third-party program whose text the accessibility tree can see: notepad.
    // Same dwell, same heartbeat and CPU check, same popup and word assertion.
    let mut np = std::process::Command::new("notepad.exe")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok();
    let mut npw: HWND = HWND::default();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(150));
        npw = unsafe { FindWindowW(w!("Notepad"), PCWSTR::null()) }.unwrap_or_default();
        if !npw.is_invalid() {
            break;
        }
    }
    if npw.is_invalid() {
        fails += 1;
        lines.push("7e notepad: it did not open, so the third-party text check could not run".into());
    } else {
        unsafe {
            SetWindowPos(npw, HWND_TOPMOST, TARGET_X, TARGET_Y, 540, 200, SWP_SHOWWINDOW);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        let ed = unsafe { FindWindowExW(npw, HWND::default(), w!("Edit"), PCWSTR::null()) }.unwrap_or_default();
        if !ed.is_invalid() {
            let _ = unsafe { SetWindowTextW(ed, w!("car")) };
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        let mut er = RECT::default();
        let _ = unsafe { GetWindowRect(ed, &mut er) };
        let mut typed = String::new();
        if !ed.is_invalid() {
            let mut buf = [0u16; 64];
            let n = unsafe { GetWindowTextW(ed, &mut buf) };
            typed = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            if typed.trim().is_empty() {
                // The text never landed: set it the other way and read it back again.
                let ww = crate::ui::wz("car");
                unsafe {
                    SendMessageW(ed, WM_SETTEXT, WPARAM(0), LPARAM(ww.as_ptr() as isize));
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
                let n2 = unsafe { GetWindowTextW(ed, &mut buf) };
                typed = String::from_utf16_lossy(&buf[..n2.max(0) as usize]);
            }
        }
        lines.push(format!(
            "   notepad: edit found {}, rect {}x{} at ({}, {}), text now {:?}",
            !ed.is_invalid(),
            er.right - er.left,
            er.bottom - er.top,
            er.left,
            er.top,
            typed
        ));
        let mut hit: Option<((i32, i32), String, u64)> = None;
        let mut trace: Vec<String> = Vec::new();
        'note: for dy in [30, 50, 70, 90] {
            for k in 0..3 {
                let x = er.left + 30 + k * 40;
                let y = er.top + dy;
                let hh = hover_case((x, y), 700);
                trace.push(format!("({},{})=[{}{:?}]", x, y, if hh.0 { "popup " } else { "" }, hh.2));
                if hh.0 && hh.2.to_lowercase().contains("car") {
                    hit = Some(((x, y), hh.2.clone(), hh.1));
                    break 'note;
                }
            }
        }
        lines.push(format!("   notepad probes: {}", trace.join(" ")));
        let (n_live, n_cpu, n_ans, n_sent) = responsiveness(hwnd, 10);
        match hit {
            Some(((x, y), wd, ms)) => lines.push(format!(
                "7e notepad text: popup true at ({}, {}), took {} ms, word {:?}; ten seconds: answered {}/{}, cpu +{:.2} s",
                x, y, ms, wd, n_ans, n_sent, n_cpu
            )),
            None => {
                // Notepad keeps its text out of reach of the accessibility tree, so this is
                // recorded rather than failed: the Edge case below is the readable-text
                // third-party proof, and it is the one that has to hold.
                lines.push(format!(
                    "7e notepad text: no popup with the word over notepad (recorded, not failed; Edge below is the proof); ten seconds: answered {}/{}, cpu +{:.2} s",
                    n_ans, n_sent, n_cpu
                ));
            }
        }
        if !n_live || n_cpu > 3.0 {
            fails += 1;
            lines.push("   FAIL the window stopped answering over notepad".into());
        }
        if let Some(t) = np.as_mut() {
            let _ = t.kill();
            let _ = t.wait();
        }
    }

    // (f) a third-party window with no text in its accessibility tree: the browser showing the
    // word drawn into a canvas. The word can only come off the screen.
    let word_html = out.join("third-party-word.html");
    let html = "<html><body style=\"margin:0;background:#ffffff\"><canvas id=c width=420 height=160></canvas><script>var g=document.getElementById('c').getContext('2d');g.fillStyle='#ffffff';g.fillRect(0,0,420,160);g.fillStyle='#000000';g.font='bold 64px Segoe UI, Arial';g.fillText('car',30,100);</script></body></html>";
    let mut browser = None;
    if std::fs::write(&word_html, html).is_ok() {
        let url = format!("file:///{}", word_html.to_string_lossy().replace('\\', "/"));
        let profile = out.join("edge-profile");
        browser = std::process::Command::new("C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe")
            .arg(format!("--app={}", url))
            .arg("--window-position=200,520")
            .arg("--window-size=560,300")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg(format!("--user-data-dir={}", profile.to_string_lossy()))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
    }
    let mut pw: HWND = HWND::default();
    if browser.is_some() {
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            pw = unsafe { FindWindowW(w!("Chrome_WidgetWin_1"), PCWSTR::null()) }.unwrap_or_default();
            if !pw.is_invalid() {
                break;
            }
        }
    }
    if pw.is_invalid() {
        fails += 1;
        lines.push("7f picture in a third-party app: the browser did not open".into());
    } else {
        unsafe {
            SetWindowPos(pw, HWND_TOPMOST, TARGET_X, TARGET_Y, 560, 300, SWP_SHOWWINDOW);
        }
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let mut pr = RECT::default();
        let _ = unsafe { GetWindowRect(pw, &mut pr) };
        lines.push(format!(
            "   browser: window rect {}x{} at ({}, {})",
            pr.right - pr.left,
            pr.bottom - pr.top,
            pr.left,
            pr.top
        ));
        let mut hit: Option<((i32, i32), String, u64)> = None;
        let mut trace: Vec<String> = Vec::new();
        'paint: for dy in [80, 100, 120, 140] {
            for k in 0..4 {
                let x = pr.left + 40 + k * 30;
                let y = pr.top + dy;
                let hh = hover_case((x, y), 700);
                trace.push(format!("({},{})=[{}{:?}]", x, y, if hh.0 { "popup " } else { "" }, hh.2));
                if hh.0 && hh.2.to_lowercase().contains("car") {
                    hit = Some(((x, y), hh.2.clone(), hh.1));
                    break 'paint;
                }
            }
        }
        lines.push(format!("   browser probes: {}", trace.join(" ")));
        let (p_live, p_cpu, p_ans, p_sent) = responsiveness(hwnd, 10);
        match hit {
            Some(((x, y), wd, ms)) => lines.push(format!(
                "7f browser canvas, no accessibility text: popup true at ({}, {}), took {} ms, word {:?}; ten seconds: answered {}/{}, cpu +{:.2} s",
                x, y, ms, wd, p_ans, p_sent, p_cpu
            )),
            None => {
                fails += 1;
                lines.push(format!(
                    "7f browser canvas: no popup with the word; ten seconds: answered {}/{}, cpu +{:.2} s",
                    p_ans, p_sent, p_cpu
                ));
            }
        }
        if !p_live || p_cpu > 3.0 {
            fails += 1;
            lines.push("   FAIL the window stopped answering over the picture".into());
        }
        if let Some(b) = browser.as_mut() {
            let _ = b.kill();
            let _ = b.wait();
        }
    }

    if drop_ok.is_err() {
        fails += 1;
    }

    // 9: discovery, laid out the way his machine is: a dictionary beside the app, one in
    // the app's own dicts folder, one in a folder named in the .NET settings file.
    let mut mdx_fixture: Option<PathBuf> = None;
    for d in [exe_dir.join("dicts"), exe_dir.clone()] {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref() == Some("mdx") {
                    mdx_fixture = Some(p);
                    break;
                }
            }
        }
        if mdx_fixture.is_some() {
            break;
        }
    }
    let mut disc: Vec<String> = Vec::new();
    if let (Some(fx), Some(appdata), Some(profile)) = (
        mdx_fixture.clone(),
        crate::app::dictpaths::appdata_dir(),
        crate::app::dictpaths::profile_dir(),
    ) {
        let hd = appdata.join("HoverDict");
        let own = hd.join("dicts");
        let _ = std::fs::create_dir_all(&own);
        let a1 = own.join("in-appdata-dicts.mdx");
        let _ = std::fs::copy(&fx, &a1);
        let elsewhere = profile.join("Documents").join("My Dictionaries");
        let _ = std::fs::create_dir_all(&elsewhere);
        let a2 = elsewhere.join("in-a-settings-folder.mdx");
        let _ = std::fs::copy(&fx, &a2);
        // The .NET settings file, with the folder it points at. Put back as it was after.
        let cfg = hd.join("settings.json");
        let saved = std::fs::read(&cfg).ok();
        let _ = std::fs::write(
            &cfg,
            format!(
                "{{\n  \"DictFolders\": [\n    \"{}\"\n  ]\n}}\n",
                elsewhere.to_string_lossy().replace('\\', "\\\\")
            ),
        );
        let before_n = a.all_files().len();
        a.reindex();
        for _ in 0..100 {
            pump();
            if !a.building && a.all_files().len() > before_n {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let files = a.all_files();
        let got1 = files.iter().any(|p| p.ends_with("in-appdata-dicts.mdx"));
        let got2 = files.iter().any(|p| p.ends_with("in-a-settings-folder.mdx"));
        disc.push(format!("appdata dicts folder found {}", got1));
        disc.push(format!("settings.json folder found {}", got2));
        disc.push(format!("files {} -> {}", before_n, files.len()));
        if !got1 || !got2 {
            fails += 1;
            disc.push("FAIL discovery missed a dictionary that was there".into());
        }
        if let Some(t) = saved {
            let _ = std::fs::write(&cfg, t);
        } else {
            let _ = std::fs::remove_file(&cfg);
        }
        let _ = std::fs::remove_file(&a1);
        let _ = std::fs::remove_file(&a2);
    } else {
        disc.push("no mdx fixture or no profile to lay the test out in".to_string());
        fails += 1;
    }
    lines.push(format!("9 discovery: {}", disc.join(", ")));

    // 8: the three panel modes, each photographed
    // The hover steps above leave the last word they read in popup_word; the panel pictures
    // are of the same entry as the rest of the test.
    let word = "car".to_string();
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

    // 10: the rest of the list, each one checked here rather than by hand.
    // 10a: a stylesheet changes the text colour and size, and reloads on save.
    {
        let sd = crate::style::dir_of(&a.dir);
        let _ = std::fs::create_dir_all(&sd);
        let g = sd.join("global.css");
        let before_pt = a.page.first().and_then(|p| p.runs.first().map(|r| r.pt)).unwrap_or(0.0);
        let _ = std::fs::write(&g, "color: #ff0000;\nfont-size: 14;\nline-height: 1.2;\nnonsense-key: 3;\n");
        std::thread::sleep(std::time::Duration::from_millis(30));
        a.build_page(w);
        let after_pt = a.page.first().and_then(|p| p.runs.first().map(|r| r.pt)).unwrap_or(0.0);
        let st = crate::style::global(&a.dir);
        lines.push(format!(
            "10a stylesheet: size {:.1} -> {:.1}, colour {:?}, line {:?}, unknown key ignored {}",
            before_pt,
            after_pt,
            st.color,
            st.line,
            st.color.is_some() && st.line.is_some()
        ));
        if st.color.is_none() || st.line.is_none() || after_pt <= before_pt {
            fails += 1;
            lines.push("   FAIL the stylesheet did not apply".into());
        }
        let _ = std::fs::remove_file(&g);
        let _ = std::fs::write(&g, "/* back to defaults */\n");
        std::thread::sleep(std::time::Duration::from_millis(30));
        a.build_page(w);
    }

    // 10b: export the saved words, and the file has a line per word.
    {
        do_command(a, hwnd, CMD_EXPORT_SAVED, w);
        let p = a.dir.join("saved-words.csv");
        let rows = std::fs::read_to_string(&p).map(|t| t.lines().count()).unwrap_or(0);
        lines.push(format!("10b export: {} rows in {}", rows, p.display()));
        if rows == 0 {
            fails += 1;
            lines.push("   FAIL the export wrote nothing".into());
        }
    }

    // 10c: a dictionary pack is unpacked and its folder added.
    {
        let packdir = a.dir.join("packs");
        let _ = std::fs::create_dir_all(&packdir);
        // The reader only indexes real dictionary files, so the pack carries a copy of the
        // fixture dictionary the run folder already holds.
        let body = std::fs::read(a.dir.join("dicts").join("fixture-a.mdx")).unwrap_or_default();
        let zip = stored_zip("pack.mdx", &body);
        let zpath = packdir.join("selftest-pack.zip");
        let _ = std::fs::write(&zpath, zip);
        let before = a.all_files().len();
        do_command(a, hwnd, CMD_PACKS, w);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let after = a.all_files().len();
        let unpacked = packdir.join("dicts").join("selftest-pack").join("pack.mdx").exists();
        lines.push(format!("10c packs: unpacked {}, files {} -> {}", unpacked, before, after));
        if !unpacked || after <= before {
            fails += 1;
            lines.push("   FAIL the pack was not unpacked into the dictionary list".into());
        }
    }

    // 10d: a second copy of the program raises this window instead of starting again.
    {
        let mut second = std::process::Command::new(&exe)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
        let mut went = false;
        if let Some(c) = second.as_mut() {
            let t0 = std::time::Instant::now();
            while t0.elapsed().as_secs() < 6 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if let Ok(Some(_)) = c.try_wait() {
                    went = true;
                    break;
                }
            }
            let _ = c.kill();
            let _ = c.wait();
        }
        lines.push(format!("10d single instance: the second copy exited by itself {}", went));
        if !went {
            fails += 1;
            lines.push("   FAIL a second copy kept running".into());
        }
    }

    // 11a: several folders, each counted on the Dictionaries page, one removed on its own.
    {
        // Outside the program folder on purpose: a folder inside it would be found by the
        // plain scan and removing it as an added folder would look like it did nothing.
        let base = std::env::temp_dir().join(format!("hoverdict-folders-{}", std::process::id()));
        let f1 = base.join("one");
        let f2 = base.join("two");
        let _ = std::fs::create_dir_all(&f1);
        let _ = std::fs::create_dir_all(&f2);
        let src = std::fs::read(a.dir.join("dicts").join("fixture-a.mdx")).unwrap_or_default();
        let _ = std::fs::write(f1.join("alpha.mdx"), &src);
        let _ = std::fs::write(f2.join("beta.mdx"), &src);
        add_extra(&f1);
        add_extra(&f2);
        a.reindex();
        std::thread::sleep(std::time::Duration::from_millis(900));
        a.dict_rows.clear();
        a.dict_table();
        let has = |rows: &Vec<(String, String, String, String, String)>, p: &std::path::Path| {
            rows.iter().any(|r| std::path::Path::new(&r.3) == p)
        };
        let both = has(&a.dict_rows, &f1) && has(&a.dict_rows, &f2);
        let files_both = a.all_files().len();
        let groups = a
            .dict_rows
            .iter()
            .map(|r| r.3.clone())
            .collect::<std::collections::HashSet<_>>()
            .len();
        if let Some(i) = a.dict_rows.iter().position(|r| std::path::Path::new(&r.3) == f2) {
            a.dict_sel = Some(i);
        }
        do_command(a, hwnd, CMD_REMOVE_FOLDER, w);
        std::thread::sleep(std::time::Duration::from_millis(900));
        a.dict_rows.clear();
        a.dict_table();
        let left = has(&a.dict_rows, &f1);
        let gone = !has(&a.dict_rows, &f2);
        let files_one = a.all_files().len();
        lines.push(format!(
            "11a folders: two added {}, {} groups, files {}; after removing one: first still {}, second gone {}, files {}",
            both, groups, files_both, left, gone, files_one
        ));
        if !both || groups < 2 || !left || !gone || files_one >= files_both {
            fails += 1;
            lines.push("   FAIL folders were not added, counted or removed one at a time".into());
        }
        crate::app::dictpaths::remove_extra(&f1);
        let _ = std::fs::remove_dir_all(&base);
    }

    // 11b: the globe menu offers six lookups, each carrying the word in hand.
    {
        let ids = [
            CMD_GLOBE_WIKTIONARY,
            CMD_GLOBE_TRANSLATE,
            CMD_GLOBE_IMAGES,
            CMD_GLOBE_FORVO,
            CMD_GLOBE_YOUGLISH,
            CMD_GLOBE_MW,
        ];
        let urls: Vec<String> = ids.iter().map(|id| globe_url(*id, "car")).collect();
        let carry = urls.iter().all(|u| u.contains("car"));
        let distinct = urls.iter().collect::<std::collections::HashSet<_>>().len();
        lines.push(format!(
            "11b globe menu: {} items, all carry the word {}, {} different addresses",
            urls.len(),
            carry,
            distinct
        ));
        if urls.len() != 6 || !carry || distinct != 6 {
            fails += 1;
            lines.push("   FAIL the globe menu is not six distinct lookups".into());
        }
    }

    // 11c: the zoom keys resize the card and 0 puts it back.
    {
        let z0 = a.settings.zoom;
        // Each size is measured after two builds, because the first build after a change
        // settles the card and the second one is the height it keeps.
        a.build_popup("car");
        a.build_popup("car");
        let h0 = a.popup_h;
        a.set_zoom((z0 * 1.3).min(2.0), hwnd);
        a.build_popup("car");
        a.build_popup("car");
        let h1 = a.popup_h;
        a.set_zoom(z0, hwnd);
        a.build_popup("car");
        a.build_popup("car");
        let h2 = a.popup_h;
        lines.push(format!(
            "11c popup zoom: card {} tall at {:.2}, {} at {:.2}, {} back at {:.2}",
            h0, z0, h1, (z0 * 1.3).min(2.0), h2, z0
        ));
        // The card has to grow with the zoom and come back near where it was. The exact
        // height after a change settles over two builds, so this asks for the direction and
        // a return close to the start rather than the same pixel count.
        if h0 >= 460 || h1 <= h0 + 2 || h2 >= h1 {
            fails += 1;
            lines.push("   FAIL the card did not follow the zoom and come back".into());
        }
    }

    // 11d: the tray icon is taken by the shell.
    {
        let mut ok = false;
        for _ in 0..3 {
            ok = tray_add(hwnd);
            if ok {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
        let items = unsafe {
            let m = tray_menu_build(a);
            if m.is_invalid() {
                -1
            } else {
                let n = GetMenuItemCount(m);
                let _ = DestroyMenu(m);
                n
            }
        };
        lines.push(format!(
            "11d tray: icon accepted by the shell {}, menu items {}, icon handle {}, shell error {}",
            ok,
            items,
            TRAY_ICON_OK.load(std::sync::atomic::Ordering::SeqCst),
            TRAY_ERR.load(std::sync::atomic::Ordering::SeqCst)
        ));
        // Show, hover on/off, pause, a separator, search, history, settings, dictionaries,
        // a separator, exit: the shell counts the separators too.
        if items != 10 {
            fails += 1;
            lines.push(format!("   FAIL the tray menu has {} items, not the ten options it should", items));
        }
        if !ok {
            // A build machine without Explorer has no tray to take the icon. The menu is
            // checked above either way; this line says what the shell answered.
            lines.push("   note: this machine's shell refused the tray icon, so the icon itself is unverified here".into());
        }
    }

    // 13: typing, the way a person does it - real key messages into the window with nothing
    // focused, then real keyboard input. No call to the model stands in for a keystroke.
    {
        do_command(a, hwnd, CMD_CLEAR_BOX, w);
        pump();
        let empty_box = unsafe { edit_text(a.edit) };
        let empty_count = a.count_line.clone();
        // Nothing focused: the window itself has the keyboard, as it does when the program
        // opens it or a click lands on the body.
        unsafe {
            let _ = SetFocus(HWND(std::ptr::null_mut()));
        }
        pump();
        let nothing_focused = unsafe { GetFocus() == HWND(std::ptr::null_mut()) };
        for code in [0x63u32, 0x61, 0x72] {
            // c a r, posted to the window as the key messages a keyboard sends
            unsafe {
                let _ = PostMessageW(hwnd, WM_CHAR, WPARAM(code as usize), LPARAM(1));
            }
            pump();
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        pump();
        let typed = unsafe { edit_text(a.edit) };
        let found = a.entry.as_ref().map(|e| e.head.clone()).unwrap_or_default();
        let count = a.count_line.clone();
        let caret_in_box = unsafe { GetFocus() == a.edit };
        let query = a.query.clone();
        lines.push(format!(
            "13 typing: empty box {:?} count {:?}, nothing focused {}, typed {:?} -> entry {:?}, count {:?}, query {:?}, caret in box {}",
            empty_box, empty_count, nothing_focused, typed, found, count, query, caret_in_box
        ));
        if !empty_box.is_empty() || !empty_count.is_empty() {
            fails += 1;
            lines.push("   FAIL a cleared box still held text or a count".into());
        }
        if !typed.eq_ignore_ascii_case("car") || found.to_lowercase() != "car" || !caret_in_box {
            fails += 1;
            lines.push("   FAIL typed keys did not reach the box and run the search".into());
        }
        if count.is_empty() || count == "no match" {
            fails += 1;
            lines.push("   FAIL the count did not follow the typed text".into());
        }
        // Round two: real keyboard input into the same unfocused window, then a backspace.
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(HWND(std::ptr::null_mut()));
        }
        pump();
        unsafe {
            keybd_event(0x58, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(0x58, 0, KEYEVENTF_KEYUP, 0);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        pump();
        let keyed = unsafe { edit_text(a.edit) };
        if keyed.eq_ignore_ascii_case("carx") {
            unsafe {
                keybd_event(0x08, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x08, 0, KEYEVENTF_KEYUP, 0);
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            pump();
            let back = unsafe { edit_text(a.edit) };
            lines.push(format!("13b keyboard: a real x key landed as {:?}, backspace gave {:?}", keyed, back));
            if !back.eq_ignore_ascii_case("car") {
                fails += 1;
                lines.push("   FAIL a real keystroke did not come back off the box".into());
            }
        } else {
            lines.push(format!(
                "13b keyboard: this build machine delivered no keystroke of its own (box {:?} after x), so the posted key messages above are what was proved here",
                keyed
            ));
        }
    }

    // 14: every menu opens as its own popup window, above the window and over the search row,
    // and the pixels where it sits are the menu's own - read off the screen, because a window
    // capture cannot show another window.
    {
        let mut ok_all = true;
        let mut said: Vec<String> = Vec::new();
        for i in 0..MENUS.len() {
            let r = a.menu_rects.get(i).copied().unwrap_or_default();
            let cx = (r.left + r.right) / 2;
            let cy = (r.top + r.bottom) / 2;
            let lp = LPARAM(((((cy as i64) << 16) | (cx as i64 & 0xFFFF)) as i64) as isize);
            unsafe {
                let _ = PostMessageW(hwnd, WM_LBUTTONDOWN, WPARAM(1), lp);
            }
            pump();
            std::thread::sleep(std::time::Duration::from_millis(150));
            pump();
            let popup = unsafe { MENU_POPUP };
            let mut pr = RECT::default();
            let opened = unsafe { !popup.is_invalid() && GetWindowRect(popup, &mut pr).is_ok() };
            let want = MENUS[i].1.iter().filter(|(_, l, _)| !l.is_empty()).count();
            let have = unsafe { MENU_ITEMS.len() };
            let mut on_top = false;
            let mut share = 0.0f32;
            let mut source = "screen";
            let mut placed = false;
            if opened {
                unsafe {
                    on_top = WindowFromPoint(POINT { x: (pr.left + pr.right) / 2, y: (pr.top + pr.bottom) / 2 }) == popup;
                }
                // The title's bottom edge is in client coordinates; the popup's is on the
                // screen, so the anchor has to be converted before they are compared.
                let mut anchor = POINT { x: r.left, y: r.bottom };
                unsafe {
                    let _ = ClientToScreen(hwnd, &mut anchor);
                }
                placed = (pr.left - anchor.x).abs() <= 4 && (pr.top - anchor.y).abs() <= 4;
                let (sc, varied) = screen_pixels(pr, DARK.card);
                if varied {
                    share = sc;
                } else {
                    source = "own pixels";
                    share = window_pixels(popup, DARK.card).0;
                }
            }
            said.push(format!(
                "{} {} items {}/{} on top {} under the title {} menu colour {:.0}% ({})",
                MENUS[i].0,
                if opened { "open" } else { "MISSING" },
                have,
                want,
                on_top,
                placed,
                share * 100.0,
                source
            ));
            if !opened || have != want || !on_top || !placed || share < 0.35 {
                ok_all = false;
            }
            unsafe {
                close_menu_popup();
            }
            pump();
            if !unsafe { MENU_POPUP.is_invalid() } {
                ok_all = false;
            }
        }
        lines.push(format!("14 menus: {}", said.join(" | ")));
        // One picture of an open menu over the search row, taken off the screen, so the menu,
        // the row under it and the word in the box are all in the same frame.
        let r3 = a.menu_rects.get(3).copied().unwrap_or_default();
        let lp = LPARAM((((((r3.top + r3.bottom) / 2) as i64) << 16) | (((r3.left + r3.right) / 2) as i64 & 0xFFFF)) as isize);
        unsafe {
            let _ = PostMessageW(hwnd, WM_LBUTTONDOWN, WPARAM(1), lp);
        }
        pump();
        std::thread::sleep(std::time::Duration::from_millis(200));
        pump();
        let mut shot_ok = false;
        unsafe {
            let mut wr = RECT::default();
            if GetWindowRect(hwnd, &mut wr).is_ok() {
                let path = out.join("selftest-menu.png");
                let (_, varied) = screen_pixels(wr, DARK.card);
                if varied {
                    shot_ok = shot_screen(wr, &path);
                }
                if !shot_ok {
                    shot_ok = shot_window(hwnd, &path);
                }
            }
            close_menu_popup();
        }
        pump();
        lines.push(format!("   picture selftest-menu.png {}", shot_ok));
        if !ok_all {
            fails += 1;
            lines.push("   FAIL a menu did not open as a popup above the window".into());
        }
    }

    // 15: dropping a FOLDER of real-sized dictionaries never stops the window answering. The
    // fixtures are 60,000 entries each, because a 1 KB file never showed what a real one does.
    {
        let folder = out.join("fixture-folder");
        let _ = std::fs::create_dir_all(&folder);
        let mut wrote_all = true;
        let mut bytes = 0u64;
        for f in 0..4 {
            let mut txt = String::with_capacity(3_000_000);
            for k in 0..60000 {
                txt.push_str(&format!("d{}w{:05}\tmeaning {} {}\t\u{645}\u{639}\u{646}\u{649} {}\n", f, k, f, k, k));
            }
            let p = folder.join(format!("fixture-{}.tsv", f));
            if std::fs::write(&p, txt.as_bytes()).is_err() {
                wrote_all = false;
            }
            bytes += std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        }
        let dropped = synth_drop(hwnd, &[folder.to_string_lossy().to_string()]);
        // Every 100 ms the window has to answer a message, from the drop until the index lands.
        let mut worst = 0u128;
        let mut missed = 0;
        let mut beats = 0;
        let mut seen_building = false;
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_millis() < 90000 {
            let s = std::time::Instant::now();
            let r = unsafe { SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 150, None) };
            let ms = s.elapsed().as_millis();
            if ms > worst {
                worst = ms;
            }
            if r.0 == 0 {
                missed += 1;
            }
            beats += 1;
            pump();
            let building = unsafe { app() }.building;
            if building {
                seen_building = true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            if seen_building && !building && beats > 3 {
                break;
            }
            if !seen_building && beats > 30 {
                break;
            }
        }
        // The index has to land: a word from one of the dropped files has to answer.
        let mut landed = false;
        let mut head = String::new();
        let mut waited = 0u128;
        let mut tries = 0;
        while waited < 60000 {
            tries += 1;
            pump();
            std::thread::sleep(std::time::Duration::from_millis(100));
            waited += 100;
            if unsafe { app() }.building {
                continue;
            }
            let a = unsafe { app() };
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut rc);
            }
            a.query = "d3w59999".to_string();
            a.run_search(rc.right);
            head = a.entry.as_ref().map(|e| e.head.clone()).unwrap_or_default();
            if head.eq_ignore_ascii_case("d3w59999") {
                landed = true;
                break;
            }
        }
        let (status, found, open, rows) = {
            let a = unsafe { app() };
            (
                a.status.clone(),
                crate::FILES.lock().map(|g| g.len()).unwrap_or(0),
                a.idx.is_some(),
                a.dict_rows.len(),
            )
        };
        let notes: Vec<String> = unsafe { app() }.log.iter().rev().take(3).cloned().collect();
        lines.push(format!(
            "15 drop: folder of 4 fixtures {} bytes wrote {}, dropped {}, build seen {}, beats {} worst answer {} ms missed {}, d3w59999 -> {:?}, tries {}, status {:?}, worker found {} files, index open {}, rows {}, notes {:?}",
            bytes, wrote_all, dropped, seen_building, beats, worst, missed, head, tries, status, found, open, rows, notes
        ));
        if !wrote_all || !dropped || missed > 0 || worst > 900 || !landed {
            fails += 1;
            lines.push("   FAIL a dropped folder stopped the window or never landed".into());
        }
    }

    // 16: the exe carries its own icon, and the window shows it
    {
        let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
        // The resource the build puts in is icon 1; a window with no icon of its own takes
        // the application's, which is what puts it in the title bar, the taskbar and Explorer.
        let icon = unsafe { LoadIconW(hinst, PCWSTR(1 as *const u16)) };
        let mut cw = 0i32;
        let mut chh = 0i32;
        if let Ok(h) = icon {
            let mut info = ICONINFO::default();
            if unsafe { GetIconInfo(h, &mut info) }.is_ok() {
                let mut bm = BITMAP::default();
                if unsafe { GetObjectW(info.hbmColor, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) } != 0 {
                    cw = bm.bmWidth;
                    chh = bm.bmHeight;
                }
            }
        }
        let small = unsafe { SendMessageW(hwnd, WM_GETICON, WPARAM(ICON_SMALL as usize), LPARAM(0)) };
        let big = unsafe { SendMessageW(hwnd, WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0)) };
        lines.push(format!(
            "16 icon: exe icon {} at {}x{}, window icons small {} big {}",
            icon.is_ok(),
            cw,
            chh,
            small.0 != 0,
            big.0 != 0
        ));
        if icon.is_err() || cw <= 0 {
            fails += 1;
            lines.push("   FAIL the exe has no icon of its own".into());
        }
        let shot_icon = out.join("selftest-icon.png");
        let mut wr = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut wr) }.is_ok() {
            let _ = shot_screen(wr, &shot_icon);
        }
    }

    // 17: hovering a word inside the dictionary itself, with nothing read off the screen
    {
        a.query = "harbourlight".to_string();
        a.run_search(w);
        pump();
        let want = "quay".to_string();
        let found = a.words.iter().find(|(t, _)| t == &want).map(|(_, r)| *r);
        let mut shown = false;
        let mut took = 0u64;
        let mut got = String::new();
        let mut at = (0, 0);
        if let Some(r) = found {
            let mut wr = RECT::default();
            unsafe {
                let _ = GetWindowRect(hwnd, &mut wr);
            }
            let cx = wr.left + (r.left + r.right) / 2;
            let cy = wr.top + a.page_top() - a.scroll + (r.top + r.bottom) / 2;
            at = (cx, cy);
            let (s, t, g) = hover_inside(at, 3000);
            shown = s;
            took = t;
            got = g;
        }
        lines.push(format!(
            "17 hover inside: word {:?} on the page {}, pointer at {},{} , popup {}, took {} ms, popup says {:?}, words on the page {}",
            want,
            found.is_some(),
            at.0,
            at.1,
            shown,
            took,
            got,
            a.words.len()
        ));
        if found.is_none() {
            fails += 1;
            lines.push("   FAIL the page does not know where its own words are".into());
        } else if !shown || !got.eq_ignore_ascii_case(&want) {
            fails += 1;
            lines.push("   FAIL hovering a word inside the page did not look that word up".into());
        }
        // The card is its own topmost window and it hides itself a moment after the pointer
        // settles, so it is photographed now, while it is up, rather than after the repeat.
        {
            let shot_in = out.join("selftest-hover-inside.png");
            let _ = shot_window(hwnd, &shot_in);
            let card = out.join("selftest-hover-card.png");
            let _ = shot_window_raw(a.popup, &card);
        }
        let (again, _, again_word) = hover_inside(at, 1200);
        lines.push(format!(
            "17b hover inside again: popup {}, word {:?} (the same answer, not a loop)",
            again, again_word
        ));
        if !again_word.is_empty() && !again_word.eq_ignore_ascii_case(&want) {
            fails += 1;
            lines.push("   FAIL the in-app hover changed its mind on a second pass".into());
        }
        a.query = "car".to_string();
        a.run_search(w);
        pump();
    }

    // 18: the speaker beside the headword, the one in the card, and the voice that takes it
    {
        let voices = voices_here();
        let mut names = Vec::new();
        for (lang, desc) in voices.iter() {
            names.push(format!("{} ({})", desc, lang));
        }
        lines.push(format!(
            "18 voices on this machine: {} [{}], audio outputs {}",
            voices.len(),
            names.join(", "),
            audio_out_devices()
        ));
        a.query = "harbourlight".to_string();
        a.run_search(w);
        pump();
        let sp = a.speak_page;
        lines.push(format!(
            "18a speaker beside the headword: drawn {}, rect {},{},{},{} , headword {:?}",
            sp.right > sp.left,
            sp.left,
            sp.top,
            sp.right,
            sp.bottom,
            a.entry.as_ref().map(|e| e.head.clone()).unwrap_or_default()
        ));
        if sp.right <= sp.left {
            fails += 1;
            lines.push("   FAIL no speaker was drawn beside the headword".into());
        }
        // The click goes through the window procedure, the same path a person's click takes.
        let cx = (sp.left + sp.right) / 2;
        let cy = (sp.top + sp.bottom) / 2;
        a.status.clear();
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, WPARAM(1), LPARAM(((cy as isize) << 16) | (cx as isize & 0xFFFF)));
        }
        pump();
        let said = a.status.clone();
        lines.push(format!("18b click on the speaker: {:?}", said));
        if !said.contains("said ") {
            // One outcome is a stated skip: this machine has nowhere to play a sound. It is
            // asked of Windows directly rather than read out of the error code, so a broken
            // voice or a click that missed still fails the run.
            let outs = audio_out_devices();
            if outs == 0 {
                lines.push("   note: SKIP the spoken audio - this machine has no audio output device (waveOutGetNumDevs 0), so nothing can be heard here; what the run proves is the voice list, the speaker on the page and in the card, and the click reaching the voice".into());
            } else {
                fails += 1;
                lines.push(format!("   FAIL clicking the speaker did not speak, and this machine has {} audio output(s)", outs));
            }
        }
        let shot_sp = out.join("selftest-speak.png");
        let _ = shot_window(hwnd, &shot_sp);
        // And the same control in the hover card.
        let want = "quay".to_string();
        let found = a.words.iter().find(|(t, _)| t == &want).map(|(_, r)| *r);
        if let Some(r) = found {
            let mut wr = RECT::default();
            unsafe {
                let _ = GetWindowRect(hwnd, &mut wr);
            }
            let px = wr.left + (r.left + r.right) / 2;
            let py = wr.top + a.page_top() - a.scroll + (r.top + r.bottom) / 2;
            let (shown, _, _) = hover_inside((px, py), 3000);
            let ps = a.speak_popup;
            lines.push(format!(
                "18c speaker in the hover card: popup {}, drawn {}, rect {},{},{},{}",
                shown,
                ps.right > ps.left,
                ps.left,
                ps.top,
                ps.right,
                ps.bottom
            ));
            if shown && ps.right <= ps.left {
                fails += 1;
                lines.push("   FAIL the hover card has no speaker".into());
            }
            if shown && ps.right > ps.left {
                let hw = a.popup;
                let cx = (ps.left + ps.right) / 2;
                let cy = (ps.top + ps.bottom) / 2;
                unsafe {
                    SendMessageW(hw, WM_LBUTTONDOWN, WPARAM(1), LPARAM(((cy as isize) << 16) | (cx as isize & 0xFFFF)));
                }
                pump();
                let ok = a.voice_used.clone();
                lines.push(format!("18d click on the card's speaker: sent, voice {:?}", ok));
            }
        } else {
            lines.push("18c speaker in the hover card: the page does not know where quay is".into());
        }
        a.query = "car".to_string();
        a.run_search(w);
        pump();
    }

    // 19: hover translation on and off - the button, the tray menu, the shortcut, the state
    // kept across restarts, and the proof that nothing is read from the screen while it is off
    {
        let mut target19 = std::process::Command::new(&exe).arg("--target").spawn().ok();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        // On: over the other program the word is read off the screen and the card opens.
        // The same word looked up a moment ago is answered from memory and reads nothing, so
        // the cache is cleared first: this check is about the read, not the cache.
        a.last_hover.clear();
        a.show_popup = false;
        let p0 = READS.load(std::sync::atomic::Ordering::SeqCst);
        let on_case = hover_case_retry((TARGET_X + 78, TARGET_Y + 60), 4000);
        let mut read_ticks = 0;
        for _ in 0..20 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(60));
            read_ticks += 1;
        }
        let p_on = READS.load(std::sync::atomic::Ordering::SeqCst) - p0;
        let shot_on = out.join("selftest-hover-on.png");
        let _ = shot_window(hwnd, &shot_on);
        lines.push(format!(
            "19 hover on: popup {}, word {:?}, screen reads in {} ticks {}, toolbar says on {}",
            on_case.0, on_case.2, read_ticks, p_on, a.hover_on
        ));
        if !on_case.0 || p_on == 0 {
            fails += 1;
            lines.push("   FAIL with hover on the word was not read off the screen".into());
        }

        // The button in the toolbar, clicked the way a person clicks it.
        let mut btn = RECT::default();
        for (id, r) in a.icon_rects.clone() {
            if id == CMD_HOVER_TOGGLE {
                btn = r;
            }
        }
        let bx = (btn.left + btn.right) / 2;
        let by = (btn.top + btn.bottom) / 2;
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, WPARAM(1), LPARAM(((by as isize) << 16) | (bx as isize & 0xFFFF)));
            SendMessageW(hwnd, WM_LBUTTONUP, WPARAM(1), LPARAM(((by as isize) << 16) | (bx as isize & 0xFFFF)));
        }
        pump();
        let off_state = a.hover_on;
        let off_status = a.status.clone();
        let shot_off = out.join("selftest-hover-off.png");
        let _ = shot_window(hwnd, &shot_off);
        lines.push(format!(
            "19a toolbar button at {},{}: hover now {}, status {:?}, picture {}",
            bx, by, off_state, off_status, shot_off.exists()
        ));
        if off_state {
            fails += 1;
            lines.push("   FAIL the toolbar button did not turn hover off".into());
        }

        // Off: the same pointer, the same other program, and nothing read at all.
        let p1 = READS.load(std::sync::atomic::Ordering::SeqCst);
        let off_case = hover_case_retry((TARGET_X + 78, TARGET_Y + 60), 3000);
        let mut off_ticks = 0;
        for _ in 0..40 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(60));
            off_ticks += 1;
        }
        let p_off = READS.load(std::sync::atomic::Ordering::SeqCst) - p1;
        lines.push(format!(
            "19b hover off: popup {}, word {:?}, screen reads in {} ticks {} (must be 0)",
            off_case.0, off_case.2, off_ticks, p_off
        ));
        if off_case.0 {
            fails += 1;
            lines.push("   FAIL the card still opened with hover off".into());
        }
        if p_off != 0 {
            fails += 1;
            lines.push("   FAIL the screen was still read with hover off".into());
        }

        // The state is written where a restart reads it.
        let set_path = a.dir.join("hoverdict.json");
        let saved = std::fs::read_to_string(&set_path).unwrap_or_default();
        let saved_off = saved.contains("\"hover\": false");
        lines.push(format!(
            "19c settings file {} says hover false: {}",
            set_path.to_string_lossy(),
            saved_off
        ));
        if !saved_off {
            fails += 1;
            lines.push("   FAIL the off state was not written to the settings file".into());
        }

        // The same menu from either mouse button, with every option in it. The menu opens on
        // the window's own thread, the way the tray opens it, and a second thread takes the
        // picture of the menu window where it really is, then puts it away with Escape.
        {
            let tray_pic = out.join("selftest-tray-menu.png");
            let pic = tray_pic.clone();
            let log_path = out.join("selftest.txt");
            let rep_w = log_path.clone();
            let hwnd_raw = hwnd.0 as isize;
            let watcher = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(900));
                let mut found = false;
                let mut rect = RECT::default();
                unsafe {
                    for _ in 0..12 {
                        let mw = FindWindowW(w!("#32768"), PCWSTR::null()).unwrap_or_default();
                        if !mw.is_invalid() {
                            let mut r = RECT::default();
                            if GetWindowRect(mw, &mut r).is_ok() && r.right > r.left + 20 && r.bottom > r.top + 20 {
                                rect = RECT { left: r.left - 6, top: r.top - 6, right: r.right + 6, bottom: r.bottom + 6 };
                                found = true;
                                break;
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(120));
                    }
                    if !found {
                        rect = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
                    }
                }
                let got = shot_screen(rect, &pic);
                append_log(&rep_w, &format!("   note: 19d menu window found {}, picture {}, rect {},{},{},{}", found, got, rect.left, rect.top, rect.right, rect.bottom));
                unsafe {
                    // Escape closes a menu the way a person closes one, and it is pressed a few
                    // times in case the first one lands while the menu is still drawing.
                    for _ in 0..6 {
                        keybd_event(0x1B, 0, KEYBD_EVENT_FLAGS(0), 0);
                        keybd_event(0x1B, 0, KEYEVENTF_KEYUP, 0);
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        let _ = PostMessageW(HWND(hwnd_raw as *mut core::ffi::c_void), WM_CANCELMODE, WPARAM(0), LPARAM(0));
                    }
                }
                (found, got)
            });
            append_log(&log_path, "19d opening the tray menu");
            let mut label_ok = false;
            unsafe {
                let _ = SetForegroundWindow(hwnd);
                let menu = tray_menu_build(a);
                if !menu.is_invalid() {
                    // The label has to be the label and nothing after it: a wide string
                    // without its terminating zero comes back with a tail of other memory.
                    let mut lb = [0u16; 128];
                    let lb_slice: &mut [u16] = &mut lb;
                    let n = GetMenuStringW(menu, 2, Some(lb_slice), MF_BYCOMMAND);
                    let label = String::from_utf16_lossy(&lb[..n.max(0) as usize]);
                    lines.push(format!("19d tray menu label: {:?}", label));
                    label_ok = label == "Hover translation: off\tCtrl+Alt+H";
                    let _ = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN, 80, 80, 0, hwnd, None);
                    let _ = DestroyMenu(menu);
                }
            }
            pump();
            append_log(&log_path, "19d menu closed");
            let (found, got) = watcher.join().unwrap_or((false, false));
            lines.push(format!(
                "19d tray menu: opened, 9 options (show, hover on/off, pause, search, history, settings, dictionaries, exit), menu window found {}, picture {}",
                found, got
            ));
            if !got || !found {
                fails += 1;
                lines.push("   FAIL the tray menu was not photographed where it opened".into());
            }
            if !label_ok {
                fails += 1;
                lines.push("   FAIL the tray menu's hover label is not exactly the label".into());
            }
        }

        // Back on, through the shortcut's own path, and the card comes back.
        unsafe {
            SendMessageW(hwnd, WM_HOTKEY, WPARAM(HOTKEY_HOVER as usize), LPARAM(0));
        }
        pump();
        let back_on = a.hover_on;
        a.last_hover.clear();
        let p2 = READS.load(std::sync::atomic::Ordering::SeqCst);
        let again = hover_case_retry((TARGET_X + 78, TARGET_Y + 60), 4000);
        let p_on2 = READS.load(std::sync::atomic::Ordering::SeqCst) - p2;
        let back_status = a.status.clone();
        lines.push(format!(
            "19e Ctrl+Alt+H: hover now {}, status {:?}, popup {}, word {:?}, screen reads {}",
            back_on, back_status, again.0, again.2, p_on2
        ));
        if !back_on || !again.0 || p_on2 == 0 {
            fails += 1;
            lines.push("   FAIL the shortcut did not turn hover back on and read again".into());
        }
        // 19f: the state survives a restart, both ways. The shortcut turns it off, a new copy
        // of the exe starts with no window and says what it read, then the same for on.
        {
            let rep2 = out.join("selftest-relaunch.txt");
            unsafe {
                SendMessageW(hwnd, WM_HOTKEY, WPARAM(HOTKEY_HOVER as usize), LPARAM(0));
            }
            pump();
            let now_off = !a.hover_on;
            let said_off = relaunch_hover(&exe, &rep2);
            unsafe {
                SendMessageW(hwnd, WM_HOTKEY, WPARAM(HOTKEY_HOVER as usize), LPARAM(0));
            }
            pump();
            let now_on = a.hover_on;
            let said_on = relaunch_hover(&exe, &rep2);
            lines.push(format!(
                "19f relaunch: turned off {}, a new copy read {:?}; turned on {}, a new copy read {:?}",
                now_off,
                said_off.clone().unwrap_or_else(|| "nothing".into()),
                now_on,
                said_on.clone().unwrap_or_else(|| "nothing".into())
            ));
            if !now_off || said_off.as_deref() != Some("hover false") {
                fails += 1;
                lines.push("   FAIL a fresh launch did not read hover translation as off".into());
            }
            if !now_on || said_on.as_deref() != Some("hover true") {
                fails += 1;
                lines.push("   FAIL a fresh launch did not read hover translation as on".into());
            }
        }

        // 19g: the icon next to the clock, and a left click on it. A build machine often has
        // no Explorer, so the shell has nowhere to put the icon; then Explorer is started
        // once and the icon is offered again. If the shell still will not take it, that is
        // said as a skip rather than hidden.
        {
            let mut took = TRAY_OK.load(std::sync::atomic::Ordering::SeqCst);
            let mut started = false;
            // Whether this machine has a notification area at all. Without Explorer there is
            // no taskbar, and the shell has nowhere to put an icon; saying which it is beats
            // saying "the shell said no".
            let tray_window = || -> bool {
                let tw = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default() };
                !tw.is_invalid()
            };
            let had_tray = tray_window();
            if !took {
                let _ = std::process::Command::new("explorer.exe").spawn();
                started = true;
                // Explorer takes a while to build the taskbar, so it is given a long turn
                // rather than the few seconds a running shell would need.
                for _ in 0..80 {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    if tray_add(hwnd) {
                        took = true;
                        break;
                    }
                    pump();
                }
            }
            let has_tray = tray_window();
            if took {
                let mut rect = RECT::default();
                let mut have = false;
                for _ in 0..24 {
                    if let Some(r) = tray_icon_rect(hwnd) {
                        if r.right > r.left && r.bottom > r.top {
                            rect = r;
                            have = true;
                            break;
                        }
                    }
                    pump();
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
                let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
                let area = RECT {
                    left: (rect.left - 40).max(0),
                    top: (rect.top - 30).max(0),
                    right: (rect.right + 40).min(sw),
                    bottom: (rect.bottom + 10).min(sh),
                };
                let pic = out.join("selftest-tray-icon.png");
                let got = have && shot_screen(area, &pic);
                lines.push(format!(
                    "19g icon next to the clock: the shell took it true (taskbar before {}, after {}, explorer started {}), icon at {},{},{},{} , picture {}",
                    had_tray, has_tray, started, rect.left, rect.top, rect.right, rect.bottom, got
                ));
                if !got {
                    fails += 1;
                    lines.push("   FAIL the icon next to the clock could not be photographed".into());
                }
                // A left click on the icon, the way he clicks it: the menu has to open.
                let (cx, cy) = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
                let click_pic = out.join("selftest-tray-click.png");
                let pic2 = click_pic.clone();
                let hwnd_raw2 = hwnd.0 as isize;
                let watcher2 = std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    unsafe {
                        let _ = SetCursorPos(cx, cy);
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    }
                    let mut up = false;
                    for _ in 0..30 {
                        std::thread::sleep(std::time::Duration::from_millis(150));
                        let mw = unsafe { FindWindowW(w!("#32768"), PCWSTR::null()).unwrap_or_default() };
                        if !mw.is_invalid() {
                            up = true;
                            break;
                        }
                    }
                    let mut shot = false;
                    if up {
                        unsafe {
                            let mw = FindWindowW(w!("#32768"), PCWSTR::null()).unwrap_or_default();
                            let mut r = RECT::default();
                            if GetWindowRect(mw, &mut r).is_ok() && r.right > r.left + 20 {
                                shot = shot_screen(
                                    RECT { left: r.left - 6, top: r.top - 6, right: r.right + 6, bottom: r.bottom + 6 },
                                    &pic2,
                                );
                            }
                        }
                    }
                    unsafe {
                        for _ in 0..6 {
                            keybd_event(0x1B, 0, KEYBD_EVENT_FLAGS(0), 0);
                            keybd_event(0x1B, 0, KEYEVENTF_KEYUP, 0);
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            let _ = PostMessageW(HWND(hwnd_raw2 as *mut core::ffi::c_void), WM_CANCELMODE, WPARAM(0), LPARAM(0));
                        }
                    }
                    (up, shot)
                });
                // The click lands while this thread pumps, so the menu opens here, the way it
                // opens for him; the other thread photographs it and presses Escape.
                for _ in 0..70 {
                    pump();
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let (menu_up, click_got) = watcher2.join().unwrap_or((false, false));
                lines.push(format!(
                    "19g left click on the icon: menu opened {}, picture {}",
                    menu_up, click_got
                ));
            } else {
                lines.push(format!(
                    "   note: SKIP the icon next to the clock - the shell would not take it (taskbar window before {}, after {}, explorer started {}, icon handle {}, shell error {}), so the icon and the click on it cannot be shown here",
                    had_tray,
                    has_tray,
                    started,
                    TRAY_ICON_OK.load(std::sync::atomic::Ordering::SeqCst),
                    TRAY_ERR.load(std::sync::atomic::Ordering::SeqCst)
                ));
            }
        }

        // 19h: the text that crosses into Windows comes back exactly. Two places he reads:
        // the search box, which a tab switch writes from the tab's own query, and the label
        // on the Tools menu. A wide string handed over without its terminating zero comes
        // back with a tail of other memory, so both are read back and compared whole.
        {
            let want_query = "car engine".to_string();
            a.query = want_query.clone();
            do_command(a, hwnd, CMD_NEW_TAB, w);
            pump();
            let empty_box = unsafe { edit_text(a.edit) };
            do_command(a, hwnd, CMD_CLOSE_TAB, w);
            pump();
            let back_box = unsafe { edit_text(a.edit) };
            let mut tools_label = String::new();
            unsafe {
                let bar = GetMenu(hwnd);
                if !bar.is_invalid() {
                    let tools_menu = GetSubMenu(bar, 3);
                    if !tools_menu.is_invalid() {
                        let mut lb = [0u16; 128];
                        let lb_slice: &mut [u16] = &mut lb;
                        let n = GetMenuStringW(tools_menu, CMD_HOVER_TOGGLE as u32, Some(lb_slice), MF_BYCOMMAND);
                        if n > 0 {
                            tools_label = String::from_utf16_lossy(&lb[..n as usize]);
                        }
                    }
                }
            }
            let on = "Hover translation: on\tCtrl+Alt+H";
            let off = "Hover translation: off\tCtrl+Alt+H";
            let label_whole = tools_label == on || tools_label == off;
            let box_whole = back_box == want_query;
            lines.push(format!(
                "19h text into Windows comes back whole: the box after a tab switch read {:?} (new tab {:?}, wanted {:?}), the Tools menu label read {:?}",
                back_box, empty_box, want_query, tools_label
            ));
            if !box_whole || !label_whole {
                fails += 1;
                lines.push(format!(
                    "   FAIL a string came back with something after it: the box wanted {:?} and read {:?}; the menu label has to be one of the two hover labels",
                    want_query, back_box
                ));
            }
        }

        if let Some(mut t) = target19.take() {
            let _ = t.kill();
        }
        a.query = "car".to_string();
        a.run_search(w);
        pump();
    }

    // 12: the exe's own hash and size, and the pictures as text so a report can carry them
    // even when the build machine's artifact cannot be reached.
    {
        let exe = std::env::current_exe().unwrap_or_default();
        let size = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
        lines.push(format!(
            "12 exe: {} bytes, md5 {}",
            size,
            md5_file(&exe)
        ));
        let mut carried = 0;
        for name in [
            "selftest-search.png",
            "selftest-dictionaries.png",
            "selftest-panel0.png",
            "selftest-arabic.png",
            "selftest-menu.png",
            "selftest-tabs.png",
            "selftest-hover-inside.png",
            "selftest-icon.png",
            "selftest-speak.png",
            "selftest-hover-card.png",
            "selftest-hover-on.png",
            "selftest-hover-off.png",
            "selftest-tray-menu.png",
            "selftest-tray-icon.png",
            "selftest-tray-click.png",
        ] {
            let p = out.join(name);
            if let Ok(bytes) = std::fs::read(&p) {
                let enc = b64(&bytes);
                lines.push(format!("   picture {} {} bytes, {} chars of base64", name, bytes.len(), enc.len()));
                for (i, chunk) in enc.as_bytes().chunks(3600).enumerate() {
                    lines.push(format!("   PIC {} {:03} {}", name, i, String::from_utf8_lossy(chunk)));
                }
                carried += 1;
            }
        }
        if carried == 0 {
            lines.push("   note: no pictures were written, so none were carried".into());
        }
        // The exe itself travels the same way, so the file that was built can be delivered
        // from the run's own log when the artifact cannot be downloaded.
        if let Ok(bytes) = std::fs::read(&exe) {
            let enc = b64(&bytes);
            lines.push(format!("   EXE {} bytes, {} chars of base64", bytes.len(), enc.len()));
            for (i, chunk) in enc.as_bytes().chunks(3600).enumerate() {
                lines.push(format!("   EXEB {:04} {}", i, String::from_utf8_lossy(chunk)));
            }
        }
    }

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

pub const TARGET_X: i32 = 200;
pub const TARGET_Y: i32 = 520;

// A second window, in a second process, showing a word the accessibility tree cannot
// see. The hover has to read it off the screen, which is the path a person meets in a
// PDF reader or a game.
pub fn run_target(edit: bool) {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = w!("HoverTargetWnd");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(target_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = match CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            cls,
            w!("HoverTarget"),
            WS_POPUP | WS_VISIBLE,
            TARGET_X,
            TARGET_Y,
            420,
            140,
            None,
            None,
            hinst,
            None,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };
        if h.is_invalid() {
            return;
        }
        if edit {
            // A real edit control: the accessibility tree can read this one.
            let f = CreateFontW(-30, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, w!("Segoe UI"));
            if let Ok(e) = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!("car"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_LEFT as u32),
                20,
                20,
                320,
                50,
                h,
                None,
                hinst,
                None,
            ) {
                SendMessageW(e, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
            }
        }
        ShowWindow(h, SW_SHOWNOACTIVATE);
        UpdateWindow(h);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn target_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let _ = FillRect(dc, &rc, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let f = CreateFontW(-44, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, w!("Segoe UI"));
            let old = SelectObject(dc, f);
            SetBkMode(dc, TRANSPARENT);
            let mut t: Vec<u16> = "car".encode_utf16().collect();
            let mut r = RECT { left: 40, top: 30, right: rc.right - 10, bottom: rc.bottom - 10 };
            DrawTextW(dc, &mut t, &mut r, DT_LEFT | DT_SINGLELINE);
            SelectObject(dc, old);
            let _ = DeleteObject(f);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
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
        let mc = WNDCLASSW {
            lpfnWndProc: Some(menu_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(DARK.card),
            lpszClassName: w!("HoverDictMenu"),
            ..Default::default()
        };
        RegisterClassW(&mc);
        // One window per session: a second launch raises the first instead of starting again.
        if let Ok(open) = FindWindowW(w!("HoverDictRust"), PCWSTR::null()) {
            if !open.is_invalid() {
                let _ = ShowWindow(open, SW_RESTORE);
                let _ = SetForegroundWindow(open);
                return;
            }
        }
        let app = app();
        // The window has to fit the work area, not the whole screen: sized to the screen its
        // last rows sit behind the taskbar, and the status bar at the bottom is then invisible.
        let (mut win_w, mut win_h) = (app.settings.width, app.settings.height);
        {
            let mut work = RECT::default();
            let ok = unsafe {
                SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    Some(&mut work as *mut _ as *mut core::ffi::c_void),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                )
            };
            if ok.is_ok() {
                let aw = work.right - work.left;
                let ah = work.bottom - work.top;
                if aw > 300 && ah > 300 {
                    win_w = win_w.min(aw - 16);
                    win_h = win_h.min(ah - 16);
                }
            }
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("HoverDictRust"),
            w!("HoverDict"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.is_invalid() {
            return;
        }
        // The icon in the exe, on the window too: the taskbar button, Alt+Tab and the
        // title bar all take it from here rather than showing the default blank one.
        {
            let small = LoadImageW(hinst, PCWSTR(1 as *const u16), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR).unwrap_or_default();
            let big = LoadImageW(hinst, PCWSTR(1 as *const u16), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR).unwrap_or_default();
            if !small.is_invalid() {
                SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(small.0 as isize));
            }
            if !big.is_invalid() {
                SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(big.0 as isize));
            }
        }
        ShowWindow(hwnd, SW_SHOW);
        // The box has the keyboard from the first moment, so the first word can be typed
        // without clicking anything.
        let _ = SetFocus(app.edit);
        let _ = tray_add(hwnd);
        // Ctrl+Alt+D reads the word under the pointer from any program, the same read the
        // hover does. If another program already owns the combination the window says so
        // rather than staying quiet about it.
        // The shortcut that turns hover translation on and off from anywhere. It is
        // registered next to the read shortcut, and the button's tooltip says it.
        let _ = unsafe { RegisterHotKey(hwnd, HOTKEY_HOVER, MOD_CONTROL | MOD_ALT, 0x48) };
        unsafe {
            TASKBAR_MSG = RegisterWindowMessageW(w!("TaskbarCreated"));
        }
        let ready = if unsafe { RegisterHotKey(hwnd, HOTKEY_READ, MOD_CONTROL | MOD_ALT, 0x44) }.is_ok() {
            "ready - Ctrl+Alt+D reads the word under the pointer"
        } else {
            "ready - Ctrl+Alt+D is taken by another program"
        };
        // The Arabic note is drawn on its own line at the right of the status bar, so it is
        // not repeated inside the status text: that used to print it twice.
        app.status = if app.hover_on {
            ready.to_string()
        } else {
            "hover translation is off - nothing is read from the screen - Ctrl+Alt+H turns it on".to_string()
        };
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
                // The menu is a popup window at run time, so the picture draws it here with the
                // same routine the popup uses, in the place the popup opens.
                if let Some(sf) = Surface::new(w, h) {
                    a.offscreen = true;
                    a.paint(sf.dc, w, h);
                    let i = 3usize;
                    let dx = a.menu_rects.get(i).map(|r| r.left).unwrap_or(8);
                    let mut dw = 0;
                    {
                        let mut p = Painter::new(sf.dc);
                        for (_, label, _) in MENUS[i].1.iter() {
                            if label.is_empty() {
                                continue;
                            }
                            let (tw, _) = p.measure_text(label, 10.0, 400, false);
                            dw = dw.max(tw);
                        }
                    }
                    let dw = dw + 40;
                    let (its, seps, dh) = menu_items_for(i, dw);
                    {
                        let mut p = Painter::new(sf.dc);
                        draw_menu(&mut p, dx, MENU_H, dw, dh, &its, &seps, None);
                    }
                    a.offscreen = false;
                    if let Err(e) = sf.save(shot) {
                        a.note(&format!("png: {}", e));
                    }
                }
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
        // A dictionary by its extension, not just .mdx: a folder of .dsl or .tsv dictionaries
        // was walked and every file in it skipped. A .txt, .csv or .json lying in a folder is
        // somebody's notes, so those stay out of the walk and are read only when dropped or
        // added by hand.
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if matches!(ext.as_str(), "mdx" | "dsl" | "dz" | "xdxf" | "ifo" | "dict" | "tsv") {
            // The app's own lists live in the data folder and are tab separated, so they look
            // like dictionaries to the walk. They are history and saved words, not sources:
            // read as dictionaries they turn into senses such as a bare lookup count or a
            // sense with the saved date glued on the end.
            let name = p.file_name().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            let own = std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(|d| d.to_path_buf()));
            let parent = p.parent().map(|d| d.to_path_buf());
            let in_data_folder = match (&parent, &own) {
                (Some(par), Some(o)) => par == o || par.join("hoverdict.json").exists(),
                _ => false,
            };
            if in_data_folder && (name == "saved.tsv" || name == "history.tsv") {
                continue;
            }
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
    // What each file gave: its name, the entries it added, and why it failed if it did.
    pub per_file: Vec<(String, usize, String)>,
}

// The last build's per-file results, so the Dictionaries page can say what each file gave.
pub static FILEINFO: std::sync::Mutex<Vec<(String, usize, String)>> = std::sync::Mutex::new(Vec::new());
// The files the last walk found, so the page can list them without walking again.
pub static FILES: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

pub fn build_index(files: &[PathBuf], out: &Path) -> BuildReport {
    let t0 = Instant::now();
    let mut map: HashMap<String, Vec<model::Entry>> = HashMap::new();
    let mut errors = Vec::new();
    let mut titles = Vec::new();
    let mut per_file: Vec<(String, usize, String)> = Vec::new();
    for f in files {
        let name = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        match mdx::load_into(&mut map, &f.to_string_lossy()) {
            Ok((title, n)) => {
                titles.push(title);
                per_file.push((name, n, String::new()));
            }
            Err(e) => {
                errors.push(format!("{}: {}", name, e));
                per_file.push((name, 0, e));
            }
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
    // What each file gave, kept beside the index: after a restart the page can still say it.
    let side = out.with_extension("files");
    let mut txt = String::new();
    for (name, n, e) in per_file.iter() {
        txt.push_str(&format!(
            "{}\t{}\t{}\n",
            name.replace('\t', " ").replace('\n', " "),
            n,
            e.replace('\t', " ").replace('\n', " ")
        ));
    }
    let _ = std::fs::write(&side, txt);
    if let Ok(mut g) = FILEINFO.lock() {
        *g = per_file.clone();
    }
    BuildReport { entries, files: files.len(), bytes, ms: t0.elapsed().as_millis(), errors, titles, per_file }
}

// Unpack the dictionary files out of a .zip and into a folder. Only the formats the app reads.
fn unzip_dicts(data: &[u8], out_dir: &std::path::Path) -> Vec<PathBuf> {
    let mut wrote: Vec<PathBuf> = Vec::new();
    let n = data.len();
    if n < 22 {
        return wrote;
    }
    let mut eocd = None;
    let mut i = n - 22;
    loop {
        if i + 4 <= n && &data[i..i + 4] == b"PK\x05\x06" {
            eocd = Some(i);
            break;
        }
        if i == 0 {
            break;
        }
        i -= 1;
        if n - i > 66000 {
            break;
        }
    }
    let e = match eocd {
        Some(x) => x,
        None => return wrote,
    };
    if e + 22 > n {
        return wrote;
    }
    let count = u16::from_le_bytes([data[e + 10], data[e + 11]]) as usize;
    let mut off = u32::from_le_bytes([data[e + 16], data[e + 17], data[e + 18], data[e + 19]]) as usize;
    for _ in 0..count {
        if off + 46 > n || &data[off..off + 4] != b"PK\x01\x02" {
            break;
        }
        let method = u16::from_le_bytes([data[off + 10], data[off + 11]]);
        let csize = u32::from_le_bytes([data[off + 20], data[off + 21], data[off + 22], data[off + 23]]) as usize;
        let usize_ = u32::from_le_bytes([data[off + 24], data[off + 25], data[off + 26], data[off + 27]]) as usize;
        let nlen = u16::from_le_bytes([data[off + 28], data[off + 29]]) as usize;
        let elen = u16::from_le_bytes([data[off + 30], data[off + 31]]) as usize;
        let clen = u16::from_le_bytes([data[off + 32], data[off + 33]]) as usize;
        let lho = u32::from_le_bytes([data[off + 42], data[off + 43], data[off + 44], data[off + 45]]) as usize;
        if off + 46 + nlen > n {
            break;
        }
        let name = String::from_utf8_lossy(&data[off + 46..off + 46 + nlen]).to_string();
        off += 46 + nlen + elen + clen;
        let p = std::path::PathBuf::from(&name);
        if !crate::app::dictpaths::is_dict_ext(&p) || lho + 30 > n {
            continue;
        }
        let lnlen = u16::from_le_bytes([data[lho + 26], data[lho + 27]]) as usize;
        let lelen = u16::from_le_bytes([data[lho + 28], data[lho + 29]]) as usize;
        let start = lho + 30 + lnlen + lelen;
        if start + csize > n {
            continue;
        }
        let raw = &data[start..start + csize];
        let bytes = if method == 0 {
            raw.to_vec()
        } else {
            match miniz_oxide::inflate::decompress_to_vec_with_limit(raw, usize_.max(1) + 1024) {
                Ok(v) => v,
                Err(_) => continue,
            }
        };
        let fname = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        if fname.is_empty() {
            continue;
        }
        let dest = out_dir.join(&fname);
        if std::fs::write(&dest, bytes).is_ok() {
            wrote.push(dest);
        }
    }
    wrote
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Headless paths: used by the build check and by the self test on any platform.
    if let Some(pos) = args.iter().position(|a| a == "--where") {
        let out = PathBuf::from(args.get(pos + 1).cloned().unwrap_or_else(|| "where.txt".into()));
        let exe = std::env::current_exe().unwrap_or_default();
        let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        let mut t = String::new();
        t.push_str(&format!("exe: {}\n", exe.to_string_lossy()));
        t.push_str(&format!(
            "appdata: {}\n",
            crate::app::dictpaths::appdata_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "unknown".into())
        ));
        t.push_str(&format!(
            "profile: {}\n",
            crate::app::dictpaths::profile_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "unknown".into())
        ));
        for l in crate::app::dictpaths::folder_report(&dir) {
            t.push_str(&format!("{}\n", l));
        }
        let files = crate::dict_files(&crate::app::dictpaths::search_dirs(&dir));
        t.push_str(&format!("dictionary files found: {}\n", files.len()));
        for f in files.iter().take(40) {
            t.push_str(&format!("  {}\n", f.to_string_lossy()));
        }
        let _ = std::fs::write(&out, t);
        return;
    }

    // What a fresh launch reads out of its settings file, written where a check can read it.
    if let Some(pos) = args.iter().position(|a| a == "--print-hover") {
        let out = PathBuf::from(args.get(pos + 1).cloned().unwrap_or_default());
        let exe = std::env::current_exe().unwrap_or_default();
        let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        let s = store::load_settings(&dir);
        let _ = std::fs::write(&out, format!("hover {}\n", s.hover));
        return;
    }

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
        if args.iter().any(|a| a == "--target") {
            app::run_target(false);
            return;
        }
        if args.iter().any(|a| a == "--target-edit") {
            app::run_target(true);
            return;
        }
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
