//! Pure-Rust implementations of all individual fix functions from `ftfy.fixes`.

use std::borrow::Cow;

use crate::badness::is_bad;
use crate::codecs::decode_sloppy_windows_1252_byte;
use crate::fixer::fix_encoding;
use crate::tables::{
    HTML_ENTITIES, UTF8_CONTINUATION, UTF8_CONTINUATION_STRICT, UTF8_FIRST_OF_2, UTF8_FIRST_OF_3,
    UTF8_FIRST_OF_4, WIDTH_MAP,
};

#[inline]
fn decode_html_numeric_charref(inner: &str) -> Option<Cow<'static, str>> {
    // `inner` is the slice after "&#" and before ";"
    if inner.is_empty() {
        return None;
    }
    let (radix, digits) =
        if let Some(rest) = inner.strip_prefix('x').or_else(|| inner.strip_prefix('X')) {
            if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            (16u32, rest)
        } else {
            if !inner.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (10u32, inner)
        };

    // Parse with saturation so huge hex/dec values (like &#xffffffff;) map to > 0x10FFFF -> U+FFFD
    let mut num: u64 = 0;
    for b in digits.bytes() {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u64,
            b'a'..=b'f' => (b - b'a' + 10) as u64,
            b'A'..=b'F' => (b - b'A' + 10) as u64,
            _ => return None,
        };
        num = num.saturating_mul(radix as u64).saturating_add(d);
    }

    // Matches Python's html._invalid_charrefs
    let mapped: Option<&'static str> = match num {
        0x00 => Some("\u{FFFD}"),
        0x0D => Some("\r"),
        0x80 => Some("\u{20AC}"),
        0x81 => Some("\u{0081}"),
        0x82 => Some("\u{201A}"),
        0x83 => Some("\u{0192}"),
        0x84 => Some("\u{201E}"),
        0x85 => Some("\u{2026}"),
        0x86 => Some("\u{2020}"),
        0x87 => Some("\u{2021}"),
        0x88 => Some("\u{02C6}"),
        0x89 => Some("\u{2030}"),
        0x8A => Some("\u{0160}"),
        0x8B => Some("\u{2039}"),
        0x8C => Some("\u{0152}"),
        0x8D => Some("\u{008D}"),
        0x8E => Some("\u{017D}"),
        0x8F => Some("\u{008F}"),
        0x90 => Some("\u{0090}"),
        0x91 => Some("\u{2018}"),
        0x92 => Some("\u{2019}"),
        0x93 => Some("\u{201C}"),
        0x94 => Some("\u{201D}"),
        0x95 => Some("\u{2022}"),
        0x96 => Some("\u{2013}"),
        0x97 => Some("\u{2014}"),
        0x98 => Some("\u{02DC}"),
        0x99 => Some("\u{2122}"),
        0x9A => Some("\u{0161}"),
        0x9B => Some("\u{203A}"),
        0x9C => Some("\u{0153}"),
        0x9D => Some("\u{009D}"),
        0x9E => Some("\u{017E}"),
        0x9F => Some("\u{0178}"),
        _ => None,
    };
    if let Some(s) = mapped {
        return Some(Cow::Borrowed(s));
    }

    if (0xD800..=0xDFFF).contains(&num) || num > 0x10FFFF {
        return Some(Cow::Borrowed("\u{FFFD}"));
    }

    let cp = num as u32;
    // Matches Python's html._invalid_codepoints
    if matches!(cp, 0x01..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F..=0x9F | 0xFDD0..=0xFDEF)
        || (cp & 0xFFFF) >= 0xFFFE
    {
        return Some(Cow::Borrowed(""));
    }

    // Matches ftfy.fixes._unescape_fixup: `if ";" in unescaped: return text`
    if cp == ';' as u32 {
        return None;
    }

    char::from_u32(cp).map(|ch| Cow::Owned(ch.to_string()))
}

/// Decode HTML entities and character references (`ftfy.fixes.unescape_html`).
pub fn unescape_html(text: &str) -> Cow<'_, str> {
    if !text.as_bytes().contains(&b'&') {
        return Cow::Borrowed(text);
    }

    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut out: Option<String> = None;
    let mut last_copied = 0usize;
    let mut i = 0usize;

    while i < n {
        if bytes[i] != b'&' {
            i += 1;
            continue;
        }
        // Match `&#?[0-9A-Za-z]{1,24};`
        let start = i;
        let mut j = i + 1;
        let is_numeric = j < n && bytes[j] == b'#';
        if is_numeric {
            j += 1;
        }
        let body_start = j;
        while j < n && j - body_start < 24 && bytes[j].is_ascii_alphanumeric() {
            j += 1;
        }
        if j > body_start && j < n && bytes[j] == b';' {
            let body = &text[body_start..j];
            let replacement: Option<Cow<'static, str>> = if is_numeric {
                decode_html_numeric_charref(body)
            } else {
                HTML_ENTITIES
                    .binary_search_by_key(&body, |&(k, _)| k)
                    .ok()
                    .map(|idx| Cow::Borrowed(HTML_ENTITIES[idx].1))
            };
            if let Some(repl) = replacement {
                let buf = out.get_or_insert_with(|| String::with_capacity(n));
                buf.push_str(&text[last_copied..start]);
                buf.push_str(&repl);
                last_copied = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    match out {
        None => Cow::Borrowed(text),
        Some(mut buf) => {
            buf.push_str(&text[last_copied..]);
            Cow::Owned(buf)
        }
    }
}

/// Strip ANSI terminal escape sequences (`\033\[[0-9;]*[a-zA-Z]`).
pub fn remove_terminal_escapes(text: &str) -> Cow<'_, str> {
    if !text.as_bytes().contains(&0x1B) {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut out: Option<String> = None;
    let mut last_copied = 0usize;
    let mut i = 0usize;

    while i < n {
        if bytes[i] == 0x1B && i + 1 < n && bytes[i + 1] == b'[' {
            let mut j = i + 2;
            while j < n && (bytes[j].is_ascii_digit() || bytes[j] == b';') {
                j += 1;
            }
            if j < n && bytes[j].is_ascii_alphabetic() {
                let buf = out.get_or_insert_with(|| String::with_capacity(n));
                buf.push_str(&text[last_copied..i]);
                last_copied = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    match out {
        None => Cow::Borrowed(text),
        Some(mut buf) => {
            buf.push_str(&text[last_copied..]);
            Cow::Owned(buf)
        }
    }
}

/// Replace curly quotation marks with straight equivalents (`ftfy.fixes.uncurl_quotes`).
pub fn uncurl_quotes(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    let needs = text
        .chars()
        .any(|c| matches!(c, '\u{02BC}' | '\u{2018}'..='\u{201F}'));
    if !needs {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{02BC}' | '\u{2018}'..='\u{201B}' => out.push('\''),
            '\u{201C}'..='\u{201F}' => out.push('"'),
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[inline]
fn latin_ligature_replacement(c: char) -> Option<&'static str> {
    match c {
        'Ĳ' => Some("IJ"),
        'ĳ' => Some("ij"),
        'ŉ' => Some("ʼn"),
        'Ǳ' => Some("DZ"),
        'ǲ' => Some("Dz"),
        'ǳ' => Some("dz"),
        'Ǆ' => Some("DŽ"),
        'ǅ' => Some("Dž"),
        'ǆ' => Some("dž"),
        'Ǉ' => Some("LJ"),
        'ǈ' => Some("Lj"),
        'ǉ' => Some("lj"),
        'Ǌ' => Some("NJ"),
        'ǋ' => Some("Nj"),
        'ǌ' => Some("nj"),
        'ﬀ' => Some("ff"),
        'ﬁ' => Some("fi"),
        'ﬂ' => Some("fl"),
        'ﬃ' => Some("ffi"),
        'ﬄ' => Some("ffl"),
        'ﬅ' => Some("ſt"),
        'ﬆ' => Some("st"),
        _ => None,
    }
}

/// Break single-character Latin ligatures (`ftfy.fixes.fix_latin_ligatures`).
pub fn fix_latin_ligatures(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    if !text
        .chars()
        .any(|c| latin_ligature_replacement(c).is_some())
    {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if let Some(repl) = latin_ligature_replacement(c) {
            out.push_str(repl);
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

#[inline]
fn width_replacement(c: char) -> Option<&'static str> {
    let cp = c as u32;
    if cp != 0x3000 && !(0xFF01..0xFFF0).contains(&cp) {
        return None;
    }
    WIDTH_MAP
        .binary_search_by_key(&cp, |&(k, _)| k)
        .ok()
        .map(|idx| WIDTH_MAP[idx].1)
}

/// Replace fullwidth/halfwidth characters with standard width (`ftfy.fixes.fix_character_width`).
pub fn fix_character_width(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    if !text.chars().any(|c| width_replacement(c).is_some()) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if let Some(repl) = width_replacement(c) {
            out.push_str(repl);
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// Convert CRLF, CR, U+2028, U+2029, U+0085 to `\n` (`ftfy.fixes.fix_line_breaks`).
pub fn fix_line_breaks(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    if text.is_ascii() {
        if !bytes.contains(&b'\r') {
            return Cow::Borrowed(text);
        }
    } else if !bytes.contains(&b'\r')
        && !text
            .chars()
            .any(|c| matches!(c, '\u{2028}' | '\u{2029}' | '\u{0085}'))
    {
        return Cow::Borrowed(text);
    }

    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\u{2028}' | '\u{2029}' | '\u{0085}' => out.push('\n'),
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Fix UTF-16 surrogate pairs and unpaired surrogates inside WTF-8 byte streams.
/// Returns `(fixed_utf8_string, changed)`.
pub fn fix_surrogates_wtf8(bytes: &[u8]) -> (String, bool) {
    // Valid UTF-8 has no surrogates at all.
    if let Ok(s) = std::str::from_utf8(bytes) {
        return (s.to_owned(), false);
    }

    let mut out = String::with_capacity(bytes.len());
    let mut i = 0usize;
    let n = bytes.len();
    let mut changed = false;

    while i < n {
        let b0 = bytes[i];
        if b0 < 0x80 {
            out.push(b0 as char);
            i += 1;
            continue;
        }
        // Check for WTF-8 3-byte surrogate: 0xED [0xA0..=0xBF] [0x80..=0xBF]
        if b0 == 0xED
            && i + 2 < n
            && (0xA0..=0xBF).contains(&bytes[i + 1])
            && (0x80..=0xBF).contains(&bytes[i + 2])
        {
            changed = true;
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            // High surrogate (0xA0..=0xAF) followed by Low surrogate (0xB0..=0xBF)
            if (0xA0..=0xAF).contains(&b1)
                && i + 5 < n
                && bytes[i + 3] == 0xED
                && (0xB0..=0xBF).contains(&bytes[i + 4])
                && (0x80..=0xBF).contains(&bytes[i + 5])
            {
                let cp = (((b1 & 0x0F) as u32) << 16)
                    + (((b2 & 0x3F) as u32) << 10)
                    + (((bytes[i + 4] & 0x0F) as u32) << 6)
                    + ((bytes[i + 5] & 0x3F) as u32)
                    + 0x10000;
                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                i += 6;
            } else {
                out.push('\u{FFFD}');
                i += 3;
            }
            continue;
        }

        // Standard valid UTF-8 sequence (2, 3, or 4 bytes)
        let seq_len = if b0 < 0xE0 {
            2
        } else if b0 < 0xF0 {
            3
        } else {
            4
        };
        if i + seq_len <= n {
            if let Ok(s) = std::str::from_utf8(&bytes[i..i + seq_len]) {
                out.push_str(s);
                i += seq_len;
                continue;
            }
        }
        out.push('\u{FFFD}');
        changed = true;
        i += 1;
    }

    (out, changed)
}

#[inline]
fn is_removed_control_char(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x00..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F | 0x206A..=0x206F | 0xFEFF | 0xFFF9..=0xFFFC
    )
}

/// Remove unintended control characters (`ftfy.fixes.remove_control_chars`).
pub fn remove_control_chars(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        let needs = text
            .bytes()
            .any(|b| matches!(b, 0x00..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F));
        if !needs {
            return Cow::Borrowed(text);
        }
    } else if !text.chars().any(is_removed_control_char) {
        return Cow::Borrowed(text);
    }

    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !is_removed_control_char(c) {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// Remove leading BOM (`ftfy.fixes.remove_bom`).
pub fn remove_bom(text: &str) -> &str {
    text.trim_start_matches('\u{FEFF}')
}

/// Replace C1 control characters U+0080..=U+009F with sloppy-windows-1252 equivalents.
pub fn fix_c1_controls(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    if !text.chars().any(|c| (0x80..=0x9F).contains(&(c as u32))) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let cp = c as u32;
        if (0x80..=0x9F).contains(&cp) {
            out.push(decode_sloppy_windows_1252_byte(cp as u8));
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

#[inline]
fn is_altered_non_a0_cont(b: u8) -> bool {
    matches!(b, 0x80..=0x84 | 0x86..=0x9F | 0xA1..=0xBF)
}

#[inline]
fn match_altered_utf8_at(bytes: &[u8], i: usize) -> Option<usize> {
    let n = bytes.len();
    let b0 = bytes[i];

    // Branch 1: [\xc2\xc3\xc5\xce\xd0\xd9][ ]
    if i + 1 < n && matches!(b0, 0xC2 | 0xC3 | 0xC5 | 0xCE | 0xD0 | 0xD9) && bytes[i + 1] == b' ' {
        return Some(2);
    }
    // Branch 2: [\xe2\xe3][ ][\x80-\x84\x86-\x9f\xa1-\xbf]
    if i + 2 < n
        && matches!(b0, 0xE2 | 0xE3)
        && bytes[i + 1] == b' '
        && is_altered_non_a0_cont(bytes[i + 2])
    {
        return Some(3);
    }
    // Branch 3: [\xe0-\xe3][\x80-\x84\x86-\x9f\xa1-\xbf][ ]
    if i + 2 < n
        && (0xE0..=0xE3).contains(&b0)
        && is_altered_non_a0_cont(bytes[i + 1])
        && bytes[i + 2] == b' '
    {
        return Some(3);
    }
    // Branches 4, 5, 6: \xf0 with one space and two [\x80-\xbf]
    if i + 3 < n && b0 == 0xF0 {
        let b1 = bytes[i + 1];
        let b2 = bytes[i + 2];
        let b3 = bytes[i + 3];
        if (b1 == b' ' && (0x80..=0xBF).contains(&b2) && (0x80..=0xBF).contains(&b3))
            || ((0x80..=0xBF).contains(&b1) && b2 == b' ' && (0x80..=0xBF).contains(&b3))
            || ((0x80..=0xBF).contains(&b1) && (0x80..=0xBF).contains(&b2) && b3 == b' ')
        {
            return Some(4);
        }
    }
    None
}

/// Fast check matching `ALTERED_UTF8_RE.search(bytes)`.
pub fn has_altered_utf8(bytes: &[u8]) -> bool {
    if !bytes.contains(&b' ') {
        return false;
    }
    for i in 0..bytes.len() {
        if match_altered_utf8_at(bytes, i).is_some() {
            return true;
        }
    }
    false
}

/// Restore byte 0xA0 from spaces inside UTF-8 mojibake (`ftfy.fixes.restore_byte_a0`).
pub fn restore_byte_a0(byts: &[u8]) -> Vec<u8> {
    // Step 1: A_GRAVE_WORD_RE = b"\xc3 (?! |quele|quela|quilo|s )" -> b"\xc3\xa0 "
    let mut step1 = Vec::with_capacity(byts.len() + 4);
    let mut i = 0usize;
    let n = byts.len();
    while i < n {
        if byts[i] == 0xC3 && i + 1 < n && byts[i + 1] == b' ' {
            let rest = &byts[i + 2..];
            let excluded = rest.starts_with(b" ")
                || rest.starts_with(b"quele")
                || rest.starts_with(b"quela")
                || rest.starts_with(b"quilo")
                || rest.starts_with(b"s ");
            if !excluded {
                step1.extend_from_slice(&[0xC3, 0xA0, b' ']);
                i += 2;
                continue;
            }
        }
        step1.push(byts[i]);
        i += 1;
    }

    // Step 2: ALTERED_UTF8_RE.sub(lambda m: m.group(0).replace(b" ", b"\xa0"), step1)
    let mut out = Vec::with_capacity(step1.len());
    let mut j = 0usize;
    let m = step1.len();
    while j < m {
        if let Some(len) = match_altered_utf8_at(&step1, j) {
            for &b in &step1[j..j + len] {
                out.push(if b == b' ' { 0xA0 } else { b });
            }
            j += len;
        } else {
            out.push(step1[j]);
            j += 1;
        }
    }
    out
}

#[inline]
fn is_lossy_sub(b: u8) -> bool {
    b == 0x1A || b == b'?'
}

#[inline]
fn is_lossy_cont(b: u8) -> bool {
    b == 0x1A || (0x80..=0xBF).contains(&b)
}

#[inline]
fn is_lossy_any(b: u8) -> bool {
    b == 0x1A || b == b'?' || (0x80..=0xBF).contains(&b)
}

#[inline]
fn match_lossy_utf8_at(bytes: &[u8], i: usize) -> Option<usize> {
    let n = bytes.len();
    let b0 = bytes[i];

    // 1. [\xc2-\xdf][\x1a]
    if i + 1 < n && (0xC2..=0xDF).contains(&b0) && bytes[i + 1] == 0x1A {
        return Some(2);
    }
    // 2. [\xc2-\xc3][?]
    if i + 1 < n && matches!(b0, 0xC2 | 0xC3) && bytes[i + 1] == b'?' {
        return Some(2);
    }
    // 3. \xed[\xa0-\xaf][\x1a?]\xed[\xb0-\xbf][\x1a?\x80-\xbf]
    if i + 5 < n
        && b0 == 0xED
        && (0xA0..=0xAF).contains(&bytes[i + 1])
        && is_lossy_sub(bytes[i + 2])
        && bytes[i + 3] == 0xED
        && (0xB0..=0xBF).contains(&bytes[i + 4])
        && is_lossy_any(bytes[i + 5])
    {
        return Some(6);
    }
    // 4. \xed[\xa0-\xaf][\x1a?\x80-\xbf]\xed[\xb0-\xbf][\x1a?]
    if i + 5 < n
        && b0 == 0xED
        && (0xA0..=0xAF).contains(&bytes[i + 1])
        && is_lossy_any(bytes[i + 2])
        && bytes[i + 3] == 0xED
        && (0xB0..=0xBF).contains(&bytes[i + 4])
        && is_lossy_sub(bytes[i + 5])
    {
        return Some(6);
    }
    // 5. [\xe0-\xef][\x1a?][\x1a\x80-\xbf]
    if i + 2 < n
        && (0xE0..=0xEF).contains(&b0)
        && is_lossy_sub(bytes[i + 1])
        && is_lossy_cont(bytes[i + 2])
    {
        return Some(3);
    }
    // 6. [\xe0-\xef][\x1a\x80-\xbf][\x1a?]
    if i + 2 < n
        && (0xE0..=0xEF).contains(&b0)
        && is_lossy_cont(bytes[i + 1])
        && is_lossy_sub(bytes[i + 2])
    {
        return Some(3);
    }
    // 7, 8, 9. [\xf0-\xf4] with at least one [\x1a?] and remaining [\x1a\x80-\xbf]
    if i + 3 < n && (0xF0..=0xF4).contains(&b0) {
        let b1 = bytes[i + 1];
        let b2 = bytes[i + 2];
        let b3 = bytes[i + 3];
        if (is_lossy_sub(b1) && is_lossy_cont(b2) && is_lossy_cont(b3))
            || (is_lossy_cont(b1) && is_lossy_sub(b2) && is_lossy_cont(b3))
            || (is_lossy_cont(b1) && is_lossy_cont(b2) && is_lossy_sub(b3))
        {
            return Some(4);
        }
    }
    // 10. \x1a
    if b0 == 0x1A {
        return Some(1);
    }

    None
}

/// Replace lossy UTF-8 sequences containing 0x1A or `?` with UTF-8 U+FFFD (`ftfy.fixes.replace_lossy_sequences`).
pub fn replace_lossy_sequences(byts: &[u8]) -> Cow<'_, [u8]> {
    if !byts.contains(&0x1A) && !byts.contains(&b'?') {
        return Cow::Borrowed(byts);
    }
    let mut out: Option<Vec<u8>> = None;
    let mut last_copied = 0usize;
    let mut i = 0usize;
    let n = byts.len();

    while i < n {
        if let Some(len) = match_lossy_utf8_at(byts, i) {
            let buf = out.get_or_insert_with(|| Vec::with_capacity(n + 6));
            buf.extend_from_slice(&byts[last_copied..i]);
            buf.extend_from_slice(&[0xEF, 0xBF, 0xBD]); // UTF-8 for U+FFFD
            last_copied = i + len;
            i += len;
        } else {
            i += 1;
        }
    }

    match out {
        None => Cow::Borrowed(byts),
        Some(mut buf) => {
            buf.extend_from_slice(&byts[last_copied..]);
            Cow::Owned(buf)
        }
    }
}

#[inline]
fn in_sorted_u32(slice: &[u32], c: char) -> bool {
    slice.binary_search(&(c as u32)).is_ok()
}

#[inline]
fn match_utf8_clue_unit(chars: &[char], i: usize) -> Option<usize> {
    let n = chars.len();
    let c0 = chars[i];
    if (c0 as u32) < 0x80 {
        return None;
    }
    // Exact order from UTF8_DETECTOR_RE: first_of_2, first_of_3, first_of_4
    if i + 1 < n
        && in_sorted_u32(UTF8_FIRST_OF_2, c0)
        && in_sorted_u32(UTF8_CONTINUATION, chars[i + 1])
    {
        return Some(2);
    }
    if i + 2 < n
        && in_sorted_u32(UTF8_FIRST_OF_3, c0)
        && in_sorted_u32(UTF8_CONTINUATION, chars[i + 1])
        && in_sorted_u32(UTF8_CONTINUATION, chars[i + 2])
    {
        return Some(3);
    }
    if i + 3 < n
        && in_sorted_u32(UTF8_FIRST_OF_4, c0)
        && in_sorted_u32(UTF8_CONTINUATION, chars[i + 1])
        && in_sorted_u32(UTF8_CONTINUATION, chars[i + 2])
        && in_sorted_u32(UTF8_CONTINUATION, chars[i + 3])
    {
        return Some(4);
    }
    None
}

/// Fast check matching `UTF8_DETECTOR_RE.search(text)`.
pub fn has_utf8_detector_match(text: &str) -> bool {
    if text.is_ascii() {
        return false;
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    for i in 0..n {
        if i > 0 && in_sorted_u32(UTF8_CONTINUATION_STRICT, chars[i - 1]) {
            continue;
        }
        if match_utf8_clue_unit(&chars, i).is_some() {
            return true;
        }
    }
    false
}

/// Decode inconsistent embedded UTF-8 mojibake (`ftfy.fixes.decode_inconsistent_utf8`).
pub fn decode_inconsistent_utf8(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }

    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut byte_offsets: Vec<usize> = Vec::with_capacity(n + 1);
    for (idx, _) in text.char_indices() {
        byte_offsets.push(idx);
    }
    byte_offsets.push(text.len());

    let mut out: Option<String> = None;
    let mut last_copied_char = 0usize;
    let mut i = 0usize;

    while i < n {
        // Negative lookbehind: (?<! [utf8_continuation_strict])
        if i > 0 && in_sorted_u32(UTF8_CONTINUATION_STRICT, chars[i - 1]) {
            i += 1;
            continue;
        }
        if let Some(first_len) = match_utf8_clue_unit(&chars, i) {
            // Greedy + repetition of (first_of_2 cont | first_of_3 cont{2} | first_of_4 cont{3})
            let mut end = i + first_len;
            while end < n {
                if let Some(unit_len) = match_utf8_clue_unit(&chars, end) {
                    end += unit_len;
                } else {
                    break;
                }
            }
            let substr_char_len = end - i;
            if substr_char_len < n {
                let substr = &text[byte_offsets[i]..byte_offsets[end]];
                if is_bad(substr) {
                    let fixed = fix_encoding(substr);
                    if fixed != substr {
                        let buf = out.get_or_insert_with(|| String::with_capacity(text.len()));
                        buf.push_str(&text[byte_offsets[last_copied_char]..byte_offsets[i]]);
                        buf.push_str(&fixed);
                        last_copied_char = end;
                    }
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }

    match out {
        None => Cow::Borrowed(text),
        Some(mut buf) => {
            buf.push_str(&text[byte_offsets[last_copied_char]..]);
            Cow::Owned(buf)
        }
    }
}
