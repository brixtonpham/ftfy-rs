//! Pure-Rust, zero-dependency Unicode Normalization (UAX #15: NFC, NFD, NFKC, NFKD)
//! with zero-allocation fast paths for ASCII and already-NFC strings.

use std::borrow::Cow;

use crate::tables::{
    UNICODE_CANON_COMP, UNICODE_CANON_DECOMP, UNICODE_CCC, UNICODE_CCC0_COMP_SECONDS,
    UNICODE_COMPAT_DECOMP, UNICODE_NFC_NO,
};

const HANGUL_S_BASE: u32 = 0xAC00;
const HANGUL_L_BASE: u32 = 0x1100;
const HANGUL_V_BASE: u32 = 0x1161;
const HANGUL_T_BASE: u32 = 0x11A7;
const HANGUL_L_COUNT: u32 = 19;
const HANGUL_V_COUNT: u32 = 21;
const HANGUL_T_COUNT: u32 = 28;
const HANGUL_N_COUNT: u32 = HANGUL_V_COUNT * HANGUL_T_COUNT; // 588
const HANGUL_S_COUNT: u32 = HANGUL_L_COUNT * HANGUL_N_COUNT; // 11172

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormForm {
    Nfc,
    Nfd,
    Nfkc,
    Nfkd,
}

impl NormForm {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "NFC" => Some(Self::Nfc),
            "NFD" => Some(Self::Nfd),
            "NFKC" => Some(Self::Nfkc),
            "NFKD" => Some(Self::Nfkd),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nfc => "NFC",
            Self::Nfd => "NFD",
            Self::Nfkc => "NFKC",
            Self::Nfkd => "NFKD",
        }
    }
}

#[inline]
fn ccc(c: char) -> u8 {
    let cp = c as u32;
    if cp < 0x0300 {
        return 0;
    }
    match UNICODE_CCC.binary_search_by_key(&cp, |&(k, _)| k) {
        Ok(idx) => UNICODE_CCC[idx].1,
        Err(_) => 0,
    }
}

#[inline]
fn canon_decomp(cp: u32) -> Option<&'static str> {
    if cp < 0x00C0 {
        return None;
    }
    UNICODE_CANON_DECOMP
        .binary_search_by_key(&cp, |&(k, _)| k)
        .ok()
        .map(|idx| UNICODE_CANON_DECOMP[idx].1)
}

#[inline]
fn compat_decomp(cp: u32) -> Option<&'static str> {
    if cp < 0x00A0 {
        return None;
    }
    UNICODE_COMPAT_DECOMP
        .binary_search_by_key(&cp, |&(k, _)| k)
        .ok()
        .map(|idx| UNICODE_COMPAT_DECOMP[idx].1)
}

#[inline]
fn compose_pair(a: char, b: char) -> Option<char> {
    let a_cp = a as u32;
    let b_cp = b as u32;

    // Algorithmic Hangul L + V -> LV
    if (HANGUL_L_BASE..HANGUL_L_BASE + HANGUL_L_COUNT).contains(&a_cp)
        && (HANGUL_V_BASE..HANGUL_V_BASE + HANGUL_V_COUNT).contains(&b_cp)
    {
        let l_idx = a_cp - HANGUL_L_BASE;
        let v_idx = b_cp - HANGUL_V_BASE;
        let s = HANGUL_S_BASE + (l_idx * HANGUL_V_COUNT + v_idx) * HANGUL_T_COUNT;
        return char::from_u32(s);
    }

    // Algorithmic Hangul LV + T -> LVT
    if (HANGUL_S_BASE..HANGUL_S_BASE + HANGUL_S_COUNT).contains(&a_cp)
        && (a_cp - HANGUL_S_BASE) % HANGUL_T_COUNT == 0
        && (HANGUL_T_BASE + 1..HANGUL_T_BASE + HANGUL_T_COUNT).contains(&b_cp)
    {
        let t_idx = b_cp - HANGUL_T_BASE;
        return char::from_u32(a_cp + t_idx);
    }

    let key = ((a_cp as u64) << 21) | (b_cp as u64);
    UNICODE_CANON_COMP
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .and_then(|idx| char::from_u32(UNICODE_CANON_COMP[idx].1))
}

#[inline]
pub fn is_fast_nfc_yes_cp(cp: u32) -> bool {
    matches!(
        cp,
        0x0000..=0x02FF
            | 0x0388..=0x0482
            | 0x048A..=0x04FF
            | 0x2002..=0x20CF
            | 0x3030..=0x3098
            | 0x30A0..=0x30FF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7A3
            | 0x1F000..=0x1FAFF
    )
}

#[inline]
pub fn is_already_nfc(text: &str) -> bool {
    if text.is_ascii() {
        return true;
    }
    for c in text.chars() {
        let cp = c as u32;
        if is_fast_nfc_yes_cp(cp) {
            continue;
        }
        // Combining mark or composition exclusion or Hangul V/T or CCC==0 composition second
        if (HANGUL_V_BASE..HANGUL_V_BASE + HANGUL_V_COUNT).contains(&cp)
            || (HANGUL_T_BASE + 1..HANGUL_T_BASE + HANGUL_T_COUNT).contains(&cp)
        {
            return false;
        }
        if UNICODE_CCC.binary_search_by_key(&cp, |&(k, _)| k).is_ok() {
            return false;
        }
        if UNICODE_NFC_NO.binary_search(&cp).is_ok() {
            return false;
        }
        if UNICODE_CCC0_COMP_SECONDS.binary_search(&cp).is_ok() {
            return false;
        }
    }
    true
}

fn decompose_char(c: char, compat: bool, out: &mut Vec<char>) {
    let cp = c as u32;
    // Algorithmic Hangul syllable decomposition
    if (HANGUL_S_BASE..HANGUL_S_BASE + HANGUL_S_COUNT).contains(&cp) {
        let s_idx = cp - HANGUL_S_BASE;
        let l = HANGUL_L_BASE + s_idx / HANGUL_N_COUNT;
        let v = HANGUL_V_BASE + (s_idx % HANGUL_N_COUNT) / HANGUL_T_COUNT;
        let t = HANGUL_T_BASE + s_idx % HANGUL_T_COUNT;
        if let Some(ch) = char::from_u32(l) {
            out.push(ch);
        }
        if let Some(ch) = char::from_u32(v) {
            out.push(ch);
        }
        if t != HANGUL_T_BASE {
            if let Some(ch) = char::from_u32(t) {
                out.push(ch);
            }
        }
        return;
    }

    if let Some(mapped) = canon_decomp(cp) {
        for sub in mapped.chars() {
            decompose_char(sub, compat, out);
        }
        return;
    }

    if compat {
        if let Some(mapped) = compat_decomp(cp) {
            for sub in mapped.chars() {
                decompose_char(sub, compat, out);
            }
            return;
        }
    }

    out.push(c);
}

fn canonical_order(buf: &mut [char]) {
    // Insertion sort on runs of non-zero CCC characters (UAX #15 D109)
    let len = buf.len();
    let mut i = 1;
    while i < len {
        let c_i = ccc(buf[i]);
        if c_i == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j > 0 {
            let c_prev = ccc(buf[j - 1]);
            if c_prev == 0 || c_prev <= c_i {
                break;
            }
            buf.swap(j - 1, j);
            j -= 1;
        }
        i += 1;
    }
}

fn canonical_compose(buf: &mut Vec<char>) {
    if buf.len() < 2 {
        return;
    }
    let mut starter_idx: Option<usize> = if ccc(buf[0]) == 0 { Some(0) } else { None };
    let mut last_ccc: u8 = if starter_idx.is_some() {
        0
    } else {
        ccc(buf[0])
    };
    let mut write_idx: usize = 1;

    for read_idx in 1..buf.len() {
        let ch = buf[read_idx];
        let ch_ccc = ccc(ch);
        if let Some(s_idx) = starter_idx {
            let blocked = last_ccc != 0 && last_ccc >= ch_ccc;
            if !blocked {
                if let Some(composed) = compose_pair(buf[s_idx], ch) {
                    buf[s_idx] = composed;
                    continue;
                }
            }
        }
        if ch_ccc == 0 {
            starter_idx = Some(write_idx);
            last_ccc = 0;
        } else {
            last_ccc = ch_ccc;
        }
        buf[write_idx] = ch;
        write_idx += 1;
    }
    buf.truncate(write_idx);
}

/// Normalize `text` according to `form` (NFC, NFD, NFKC, NFKD).
/// Returns `Cow::Borrowed` without allocating when `text` is already normalized.
pub fn normalize(text: &str, form: NormForm) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    if form == NormForm::Nfc && is_already_nfc(text) {
        return Cow::Borrowed(text);
    }

    let compat = matches!(form, NormForm::Nfkc | NormForm::Nfkd);
    let compose = matches!(form, NormForm::Nfc | NormForm::Nfkc);

    let mut buf: Vec<char> = Vec::with_capacity(text.len());
    for c in text.chars() {
        decompose_char(c, compat, &mut buf);
    }
    canonical_order(&mut buf);
    if compose {
        canonical_compose(&mut buf);
    }

    let out: String = buf.into_iter().collect();
    if out == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(out)
    }
}
