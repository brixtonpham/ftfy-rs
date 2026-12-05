//! Single-byte charmap codecs, `utf-8-variants` (CESU-8 + Java modified UTF-8),
//! and `guess_bytes` matching `ftfy.bad_codecs` and `ftfy.chardata`.

use crate::tables::{
    CP437_DECODE, CP437_ENCODE, ISO_8859_2_DECODE, ISO_8859_2_ENCODE, MACROMAN_DECODE,
    MACROMAN_ENCODE, SLOPPY_WINDOWS_1250_DECODE, SLOPPY_WINDOWS_1250_ENCODE,
    SLOPPY_WINDOWS_1251_DECODE, SLOPPY_WINDOWS_1251_ENCODE, SLOPPY_WINDOWS_1252_DECODE,
    SLOPPY_WINDOWS_1252_ENCODE, SLOPPY_WINDOWS_1253_DECODE, SLOPPY_WINDOWS_1253_ENCODE,
    SLOPPY_WINDOWS_1254_DECODE, SLOPPY_WINDOWS_1254_ENCODE, SLOPPY_WINDOWS_1257_DECODE,
    SLOPPY_WINDOWS_1257_ENCODE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharmapEncoding {
    Latin1,
    SloppyWindows1252,
    SloppyWindows1251,
    SloppyWindows1250,
    SloppyWindows1253,
    SloppyWindows1254,
    SloppyWindows1257,
    Iso8859_2,
    MacRoman,
    Cp437,
}

/// The exact order in which `ftfy` tries single-byte encodings.
pub const CHARMAP_ENCODINGS: [CharmapEncoding; 10] = [
    CharmapEncoding::Latin1,
    CharmapEncoding::SloppyWindows1252,
    CharmapEncoding::SloppyWindows1251,
    CharmapEncoding::SloppyWindows1250,
    CharmapEncoding::SloppyWindows1253,
    CharmapEncoding::SloppyWindows1254,
    CharmapEncoding::SloppyWindows1257,
    CharmapEncoding::Iso8859_2,
    CharmapEncoding::MacRoman,
    CharmapEncoding::Cp437,
];

impl CharmapEncoding {
    pub fn name(self) -> &'static str {
        match self {
            Self::Latin1 => "latin-1",
            Self::SloppyWindows1252 => "sloppy-windows-1252",
            Self::SloppyWindows1251 => "sloppy-windows-1251",
            Self::SloppyWindows1250 => "sloppy-windows-1250",
            Self::SloppyWindows1253 => "sloppy-windows-1253",
            Self::SloppyWindows1254 => "sloppy-windows-1254",
            Self::SloppyWindows1257 => "sloppy-windows-1257",
            Self::Iso8859_2 => "iso-8859-2",
            Self::MacRoman => "macroman",
            Self::Cp437 => "cp437",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "latin-1" | "latin_1" | "latin1" | "iso-8859-1" | "iso_8859_1" => Some(Self::Latin1),
            "sloppy-windows-1252" | "sloppy_windows_1252" | "sloppy-cp1252" | "sloppy_cp1252" => {
                Some(Self::SloppyWindows1252)
            }
            "sloppy-windows-1251" | "sloppy_windows_1251" | "sloppy-cp1251" | "sloppy_cp1251" => {
                Some(Self::SloppyWindows1251)
            }
            "sloppy-windows-1250" | "sloppy_windows_1250" | "sloppy-cp1250" | "sloppy_cp1250" => {
                Some(Self::SloppyWindows1250)
            }
            "sloppy-windows-1253" | "sloppy_windows_1253" | "sloppy-cp1253" | "sloppy_cp1253" => {
                Some(Self::SloppyWindows1253)
            }
            "sloppy-windows-1254" | "sloppy_windows_1254" | "sloppy-cp1254" | "sloppy_cp1254" => {
                Some(Self::SloppyWindows1254)
            }
            "sloppy-windows-1257" | "sloppy_windows_1257" | "sloppy-cp1257" | "sloppy_cp1257" => {
                Some(Self::SloppyWindows1257)
            }
            "iso-8859-2" | "iso_8859_2" => Some(Self::Iso8859_2),
            "macroman" | "mac_roman" | "mac-roman" => Some(Self::MacRoman),
            "cp437" => Some(Self::Cp437),
            _ => None,
        }
    }

    #[inline]
    pub fn is_sloppy(self) -> bool {
        matches!(
            self,
            Self::SloppyWindows1252
                | Self::SloppyWindows1251
                | Self::SloppyWindows1250
                | Self::SloppyWindows1253
                | Self::SloppyWindows1254
                | Self::SloppyWindows1257
        )
    }

    #[inline]
    fn encode_table(self) -> &'static [(u32, u8)] {
        match self {
            Self::Latin1 => &[],
            Self::SloppyWindows1252 => SLOPPY_WINDOWS_1252_ENCODE,
            Self::SloppyWindows1251 => SLOPPY_WINDOWS_1251_ENCODE,
            Self::SloppyWindows1250 => SLOPPY_WINDOWS_1250_ENCODE,
            Self::SloppyWindows1253 => SLOPPY_WINDOWS_1253_ENCODE,
            Self::SloppyWindows1254 => SLOPPY_WINDOWS_1254_ENCODE,
            Self::SloppyWindows1257 => SLOPPY_WINDOWS_1257_ENCODE,
            Self::Iso8859_2 => ISO_8859_2_ENCODE,
            Self::MacRoman => MACROMAN_ENCODE,
            Self::Cp437 => CP437_ENCODE,
        }
    }

    #[inline]
    fn decode_table(self) -> Option<&'static [char; 256]> {
        match self {
            Self::Latin1 => None,
            Self::SloppyWindows1252 => Some(&SLOPPY_WINDOWS_1252_DECODE),
            Self::SloppyWindows1251 => Some(&SLOPPY_WINDOWS_1251_DECODE),
            Self::SloppyWindows1250 => Some(&SLOPPY_WINDOWS_1250_DECODE),
            Self::SloppyWindows1253 => Some(&SLOPPY_WINDOWS_1253_DECODE),
            Self::SloppyWindows1254 => Some(&SLOPPY_WINDOWS_1254_DECODE),
            Self::SloppyWindows1257 => Some(&SLOPPY_WINDOWS_1257_DECODE),
            Self::Iso8859_2 => Some(&ISO_8859_2_DECODE),
            Self::MacRoman => Some(&MACROMAN_DECODE),
            Self::Cp437 => Some(&CP437_DECODE),
        }
    }

    #[inline]
    pub fn encode_char(self, c: char) -> Option<u8> {
        let cp = c as u32;
        if self == Self::Latin1 {
            return if cp <= 0xFF { Some(cp as u8) } else { None };
        }
        if cp < 0x80 {
            if cp == 0x1A && self.is_sloppy() {
                return None;
            }
            return Some(cp as u8);
        }
        let tbl = self.encode_table();
        tbl.binary_search_by_key(&cp, |&(k, _)| k)
            .ok()
            .map(|idx| tbl[idx].1)
    }

    #[inline]
    pub fn decode_byte(self, b: u8) -> char {
        match self.decode_table() {
            None => char::from(b),
            Some(tbl) => tbl[b as usize],
        }
    }

    pub fn decode_bytes(self, bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len());
        match self.decode_table() {
            None => {
                for &b in bytes {
                    out.push(char::from(b));
                }
            }
            Some(tbl) => {
                for &b in bytes {
                    out.push(tbl[b as usize]);
                }
            }
        }
        out
    }

    /// Encode `text` into a reusable buffer `out`, returning `true` iff every char is encodable.
    pub fn try_encode_into(self, text: &str, out: &mut Vec<u8>) -> bool {
        out.clear();
        if self == Self::Latin1 && text.is_ascii() {
            out.extend_from_slice(text.as_bytes());
            return true;
        }
        out.reserve(text.len());
        for c in text.chars() {
            match self.encode_char(c) {
                Some(b) => out.push(b),
                None => return false,
            }
        }
        true
    }

    /// Encode `text` into single-byte representation if every char is encodable.
    /// Combines `possible_encoding` and `encode` in a single pass.
    pub fn try_encode(self, text: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(text.len());
        if self.try_encode_into(text, &mut out) {
            Some(out)
        } else {
            None
        }
    }

    /// Check whether `text` can be represented in `self`.
    pub fn is_possible(self, text: &str) -> bool {
        if text.is_ascii() {
            if self.is_sloppy() {
                return !text.as_bytes().contains(&0x1A);
            }
            return true;
        }
        text.chars().all(|c| self.encode_char(c).is_some())
    }
}

/// Check `possible_encoding(text, encoding_name)` for `"ascii"` and all `CHARMAP_ENCODINGS`.
pub fn possible_encoding(text: &str, encoding: &str) -> Result<bool, String> {
    if encoding == "ascii" {
        return Ok(text.is_ascii());
    }
    match CharmapEncoding::parse(encoding) {
        Some(enc) => Ok(enc.is_possible(text)),
        None => Err(format!("KeyError: {encoding:?}")),
    }
}

/// Strict `windows-1252` decoder: returns `None` on unassigned bytes (0x81, 0x8D, 0x8F, 0x90, 0x9D).
pub fn decode_windows_1252_strict(bytes: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if matches!(b, 0x81 | 0x8D | 0x8F | 0x90 | 0x9D) {
            return None;
        }
        if b == 0x1A {
            out.push('\x1A');
        } else {
            out.push(SLOPPY_WINDOWS_1252_DECODE[b as usize]);
        }
    }
    Some(out)
}

/// Decode bytes as `sloppy-windows-1252` (mapping 0x1A -> U+FFFD, holes -> U+0081 etc.).
#[inline]
pub fn decode_sloppy_windows_1252_byte(b: u8) -> char {
    SLOPPY_WINDOWS_1252_DECODE[b as usize]
}

/// Decode `bytes` using `utf-8-variants` (strict UTF-8 plus 6-byte CESU-8 surrogates
/// and 2-byte Java modified-UTF-8 null `0xC0 0x80`).
pub fn decode_utf8_variants(bytes: &[u8]) -> Option<String> {
    // Fast path: already valid standard UTF-8
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Some(s.to_owned());
    }

    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    let n = bytes.len();

    while i < n {
        let b0 = bytes[i];
        if b0 < 0x80 {
            out.push(b0 as char);
            i += 1;
            continue;
        }

        // Java modified UTF-8 null: 0xC0 0x80
        if b0 == 0xC0 && i + 1 < n && bytes[i + 1] == 0x80 {
            out.push('\0');
            i += 2;
            continue;
        }

        // 2-byte UTF-8: 0xC2..=0xDF, 0x80..=0xBF
        if (0xC2..=0xDF).contains(&b0) {
            if i + 1 >= n {
                return None;
            }
            let b1 = bytes[i + 1];
            if !(0x80..=0xBF).contains(&b1) {
                return None;
            }
            let cp = (((b0 & 0x1F) as u32) << 6) | ((b1 & 0x3F) as u32);
            out.push(char::from_u32(cp)?);
            i += 2;
            continue;
        }

        // 3-byte UTF-8 or 6-byte CESU-8
        if (0xE0..=0xEF).contains(&b0) {
            if i + 2 >= n {
                return None;
            }
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            if !(0x80..=0xBF).contains(&b1) || !(0x80..=0xBF).contains(&b2) {
                return None;
            }

            // Check 6-byte CESU-8 surrogate pair:
            // ED [A0..AF] [80..BF] ED [B0..BF] [80..BF]
            if b0 == 0xED && (0xA0..=0xAF).contains(&b1) {
                if i + 5 < n
                    && bytes[i + 3] == 0xED
                    && (0xB0..=0xBF).contains(&bytes[i + 4])
                    && (0x80..=0xBF).contains(&bytes[i + 5])
                {
                    let cp = (((b1 & 0x0F) as u32) << 16)
                        + (((b2 & 0x3F) as u32) << 10)
                        + (((bytes[i + 4] & 0x0F) as u32) << 6)
                        + ((bytes[i + 5] & 0x3F) as u32)
                        + 0x10000;
                    out.push(char::from_u32(cp)?);
                    i += 6;
                    continue;
                }
                // Isolated high surrogate is invalid in strict utf-8-variants
                return None;
            }

            // Check overlong 3-byte or isolated low surrogate
            if (b0 == 0xE0 && b1 < 0xA0) || (b0 == 0xED && b1 >= 0xA0) {
                return None;
            }

            let cp =
                (((b0 & 0x0F) as u32) << 12) | (((b1 & 0x3F) as u32) << 6) | ((b2 & 0x3F) as u32);
            out.push(char::from_u32(cp)?);
            i += 3;
            continue;
        }

        // 4-byte UTF-8: 0xF0..=0xF4
        if (0xF0..=0xF4).contains(&b0) {
            if i + 3 >= n {
                return None;
            }
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            let b3 = bytes[i + 3];
            if !(0x80..=0xBF).contains(&b1)
                || !(0x80..=0xBF).contains(&b2)
                || !(0x80..=0xBF).contains(&b3)
            {
                return None;
            }
            if (b0 == 0xF0 && b1 < 0x90) || (b0 == 0xF4 && b1 > 0x8F) {
                return None;
            }
            let cp = (((b0 & 0x07) as u32) << 18)
                | (((b1 & 0x3F) as u32) << 12)
                | (((b2 & 0x3F) as u32) << 6)
                | ((b3 & 0x3F) as u32);
            out.push(char::from_u32(cp)?);
            i += 4;
            continue;
        }

        return None;
    }

    Some(out)
}

/// Pure-Rust implementation of `ftfy.guess_bytes`.
pub fn guess_bytes(bstring: &[u8]) -> Result<(String, &'static str), String> {
    // 1. UTF-16 with BOM
    if bstring.starts_with(&[0xFE, 0xFF]) || bstring.starts_with(&[0xFF, 0xFE]) {
        let be = bstring[0] == 0xFE;
        let payload = &bstring[2..];
        if payload.len() % 2 != 0 {
            return Err("UTF-16 truncated byte sequence".to_owned());
        }
        let units: Vec<u16> = payload
            .chunks_exact(2)
            .map(|c| {
                if be {
                    u16::from_be_bytes([c[0], c[1]])
                } else {
                    u16::from_le_bytes([c[0], c[1]])
                }
            })
            .collect();
        let decoded = String::from_utf16(&units).map_err(|e| e.to_string())?;
        return Ok((decoded, "utf-16"));
    }

    // 2. Scan bytes once for 0xED, 0xC0, 0x0D, 0x0A
    let mut has_ed_or_c0 = false;
    let mut has_cr = false;
    let mut has_lf = false;
    for &b in bstring {
        match b {
            0xED | 0xC0 => has_ed_or_c0 = true,
            0x0D => has_cr = true,
            0x0A => has_lf = true,
            _ => {}
        }
    }

    if has_ed_or_c0 {
        if let Some(decoded) = decode_utf8_variants(bstring) {
            return Ok((decoded, "utf-8-variants"));
        }
    } else if let Ok(s) = std::str::from_utf8(bstring) {
        return Ok((s.to_owned(), "utf-8"));
    }

    // 3. CR without LF -> MacRoman
    if has_cr && !has_lf {
        return Ok((CharmapEncoding::MacRoman.decode_bytes(bstring), "macroman"));
    }

    // 4. Fallback: sloppy-windows-1252
    Ok((
        CharmapEncoding::SloppyWindows1252.decode_bytes(bstring),
        "sloppy-windows-1252",
    ))
}
