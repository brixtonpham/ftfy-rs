//! Pure-Rust mojibake detection heuristic matching `ftfy.badness` (`BADNESS_RE`).
//!
//! Uses a bitmask classifier over Unicode codepoints and exact leftmost-first
//! ordered matching across all 37 `BADNESS_RE` alternatives, with a zero-allocation
//! fast path for clean ASCII and non-mojibake UTF-8 text.

const COMMON: u16 = 1 << 0;
const C1: u16 = 1 << 1;
const BAD: u16 = 1 << 2;
const LAW: u16 = 1 << 3;
const CURRENCY: u16 = 1 << 4;
const START_PUNC: u16 = 1 << 5;
const END_PUNC: u16 = 1 << 6;
const NUMERIC: u16 = 1 << 7;
const KAOMOJI: u16 = 1 << 8;
const UPPER_ACCENTED: u16 = 1 << 9;
const LOWER_ACCENTED: u16 = 1 << 10;
const UPPER_COMMON: u16 = 1 << 11;
const LOWER_COMMON: u16 = 1 << 12;
const BOX: u16 = 1 << 13;

#[inline]
fn cat_mask(c: char) -> u16 {
    let cp = c as u32;
    if cp < 0x80 {
        return 0;
    }
    let mut m: u16 = 0;

    // C1 controls
    if (0x80..=0x9F).contains(&cp) {
        return C1;
    }

    // COMMON
    if matches!(
        cp,
        0x00A0 | 0x00AD | 0x00B7 | 0x00B4 | 0x2013 | 0x2014 | 0x2015 | 0x2026 | 0x2019
    ) {
        m |= COMMON;
    }

    // BAD
    if matches!(
        cp,
        0x00A6
            | 0x00A4
            | 0x00A8
            | 0x00AC
            | 0x00AF
            | 0x00B8
            | 0x0192
            | 0x02C6
            | 0x02C7
            | 0x02D8
            | 0x02DB
            | 0x02DC
            | 0x2020
            | 0x2021
            | 0x2030
            | 0x2310
            | 0x25CA
            | 0xFFFD
            | 0x00AA
            | 0x00BA
    ) {
        m |= BAD;
    }

    // LAW
    if matches!(cp, 0x00B6 | 0x00A7) {
        m |= LAW;
    }

    // CURRENCY
    if matches!(cp, 0x00A2 | 0x00A3 | 0x00A5 | 0x20A7 | 0x20AC) {
        m |= CURRENCY;
    }

    // START_PUNC
    if matches!(
        cp,
        0x00A1
            | 0x00AB
            | 0x00BF
            | 0x00A9
            | 0x0384
            | 0x0385
            | 0x2018
            | 0x201A
            | 0x201C
            | 0x201E
            | 0x2022
            | 0x2039
            | 0xF8FF
    ) {
        m |= START_PUNC;
    }

    // END_PUNC
    if matches!(cp, 0x00AE | 0x00BB | 0x02DD | 0x201D | 0x203A | 0x2122) {
        m |= END_PUNC;
    }

    // NUMERIC
    if matches!(
        cp,
        0x00B2
            | 0x00B3
            | 0x00B9
            | 0x00B1
            | 0x00BC
            | 0x00BD
            | 0x00BE
            | 0x00D7
            | 0x00B5
            | 0x00F7
            | 0x2044
            | 0x2202
            | 0x2206
            | 0x220F
            | 0x2211
            | 0x221A
            | 0x221E
            | 0x2229
            | 0x222B
            | 0x2248
            | 0x2260
            | 0x2261
            | 0x2264
            | 0x2265
            | 0x2116
    ) {
        m |= NUMERIC;
    }

    // KAOMOJI
    if matches!(
        cp,
        0x00D2..=0x00D6
            | 0x00D9..=0x00DC
            | 0x00F2..=0x00F6
            | 0x00F8..=0x00FC
            | 0x0150
            | 0x014C
            | 0x016A
            | 0x0172
            | 0x00B0
    ) {
        m |= KAOMOJI;
    }

    // UPPER_ACCENTED
    if matches!(
        cp,
        0x00C0
            ..=0x00D1
                | 0x00D8
                | 0x00DC
                | 0x00DD
                | 0x0102
                | 0x0100
                | 0x0104
                | 0x0106
                | 0x010C
                | 0x010E
                | 0x0110
                | 0x0118
                | 0x011A
                | 0x0112
                | 0x0116
                | 0x011E
                | 0x0122
                | 0x0130
                | 0x012A
                | 0x0136
                | 0x0139
                | 0x013D
                | 0x0141
                | 0x013B
                | 0x0143
                | 0x0147
                | 0x0145
                | 0x0152
                | 0x0158
                | 0x015A
                | 0x015E
                | 0x0160
                | 0x0162
                | 0x0164
                | 0x016E
                | 0x0170
                | 0x0178
                | 0x0179
                | 0x017B
                | 0x017D
                | 0x0490
    ) {
        m |= UPPER_ACCENTED;
    }

    // LOWER_ACCENTED
    if matches!(
        cp,
        0x00DF | 0x00E0
            ..=0x00F1
                | 0x0103
                | 0x0105
                | 0x0101
                | 0x0107
                | 0x010D
                | 0x010F
                | 0x0111
                | 0x0119
                | 0x011B
                | 0x0113
                | 0x0117
                | 0x011F
                | 0x0123
                | 0x012F
                | 0x012B
                | 0x0137
                | 0x013A
                | 0x013E
                | 0x0142
                | 0x013C
                | 0x0153
                | 0x0155
                | 0x015B
                | 0x015F
                | 0x0161
                | 0x0165
                | 0x00FC
                | 0x017A
                | 0x017C
                | 0x017E
                | 0x0491
                | 0xFB01
                | 0xFB02
    ) {
        m |= LOWER_ACCENTED;
    }

    // UPPER_COMMON
    if matches!(
        cp,
        0x00DE
            | 0x0391..=0x03A9
            | 0x0386
            | 0x0388
            | 0x0389
            | 0x038A
            | 0x038C
            | 0x038E
            | 0x038F
            | 0x03AA
            | 0x03AB
            | 0x0401..=0x042F
    ) {
        m |= UPPER_COMMON;
    }

    // LOWER_COMMON
    if matches!(
        cp,
        0x03B1..=0x03C9 | 0x03AC | 0x03AD | 0x03AE | 0x03AF | 0x03B0 | 0x0430..=0x045F
    ) {
        m |= LOWER_COMMON;
    }

    // BOX
    if matches!(
        cp,
        0x2502 | 0x250C | 0x2510 | 0x2518 | 0x251C | 0x2524 | 0x252C | 0x253C | 0x2550
            ..=0x256C | 0x2580 | 0x2584 | 0x2588 | 0x258C | 0x2590 | 0x2591 | 0x2592 | 0x2593
    ) {
        m |= BOX;
    }

    m
}

#[inline]
fn is_py_whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c as u32, 0x1C..=0x1F)
}

#[inline]
fn is_py_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

#[inline]
fn is_arabic_second(c: char, m: u16) -> bool {
    (m & (COMMON | CURRENCY | BAD | NUMERIC | START_PUNC)) != 0
        || matches!(c, 'Ÿ' | 'Š' | '®' | '°' | 'µ' | '»')
}

/// Try all 37 branches of `BADNESS_RE` in exact source order on an 8-slot ring buffer
/// starting at `head`, where `len` (<= 7) is the number of valid buffered chars.
#[inline]
fn match_badness_ring(
    chars: &[char; 8],
    masks: &[u16; 8],
    head: usize,
    len: usize,
    at_start: bool,
) -> Option<usize> {
    let i0 = head & 7;
    let c0 = chars[i0];
    let m0 = masks[i0];

    // 1. [{c1}]
    if (m0 & C1) != 0 {
        return Some(1);
    }

    let has1 = len >= 2;
    let i1 = (head + 1) & 7;
    let c1 = if has1 { chars[i1] } else { '\0' };
    let m1 = if has1 { masks[i1] } else { 0 };

    // Ultra-fast reject for ASCII c0
    if (c0 as u32) < 0x80
        && m1 == 0
        && !matches!(c1, 'Ã' | 'Â' | ' ' | '\t' | '\n' | '\r')
        && !(c0.is_ascii_lowercase() && is_py_whitespace(c1))
    {
        return None;
    }

    let has2 = len >= 3;
    let i2 = (head + 2) & 7;
    let c2 = if has2 { chars[i2] } else { '\0' };
    let m2 = if has2 { masks[i2] } else { 0 };

    // 2. [{bad}{lower_accented}{upper_accented}{box}{start_punc}{end_punc}{currency}{numeric}{law}] [{bad}]
    if has1
        && (m0
            & (BAD
                | LOWER_ACCENTED
                | UPPER_ACCENTED
                | BOX
                | START_PUNC
                | END_PUNC
                | CURRENCY
                | NUMERIC
                | LAW))
            != 0
        && (m1 & BAD) != 0
    {
        return Some(2);
    }

    // 3. [a-zA-Z] [{lower_common}{upper_common}] [{bad}]
    if has2
        && c0.is_ascii_alphabetic()
        && (m1 & (LOWER_COMMON | UPPER_COMMON)) != 0
        && (m2 & BAD) != 0
    {
        return Some(3);
    }

    // 4. [{bad}] [{lower_accented}{upper_accented}{box}{start_punc}{end_punc}{currency}{numeric}{law}]
    if has1
        && (m0 & BAD) != 0
        && (m1
            & (LOWER_ACCENTED
                | UPPER_ACCENTED
                | BOX
                | START_PUNC
                | END_PUNC
                | CURRENCY
                | NUMERIC
                | LAW))
            != 0
    {
        return Some(2);
    }

    // 5. [{lower_accented}{lower_common}{box}{end_punc}{currency}{numeric}] [{upper_accented}]
    if has1
        && (m0 & (LOWER_ACCENTED | LOWER_COMMON | BOX | END_PUNC | CURRENCY | NUMERIC)) != 0
        && (m1 & UPPER_ACCENTED) != 0
    {
        return Some(2);
    }

    // 6. [{box}{end_punc}{currency}{numeric}] [{lower_accented}]
    if has1 && (m0 & (BOX | END_PUNC | CURRENCY | NUMERIC)) != 0 && (m1 & LOWER_ACCENTED) != 0 {
        return Some(2);
    }

    // 7. [{lower_accented}{box}{end_punc}] [{currency}]
    if has1 && (m0 & (LOWER_ACCENTED | BOX | END_PUNC)) != 0 && (m1 & CURRENCY) != 0 {
        return Some(2);
    }

    // 8. \s [{upper_accented}] [{currency}]
    if has2 && is_py_whitespace(c0) && (m1 & UPPER_ACCENTED) != 0 && (m2 & CURRENCY) != 0 {
        return Some(3);
    }

    // 9. [{upper_accented}{box}] [{numeric}{law}]
    if has1 && (m0 & (UPPER_ACCENTED | BOX)) != 0 && (m1 & (NUMERIC | LAW)) != 0 {
        return Some(2);
    }

    // 10. [{lower_accented}{upper_accented}{box}{currency}{end_punc}] [{start_punc}] [{numeric}]
    if has2
        && (m0 & (LOWER_ACCENTED | UPPER_ACCENTED | BOX | CURRENCY | END_PUNC)) != 0
        && (m1 & START_PUNC) != 0
        && (m2 & NUMERIC) != 0
    {
        return Some(3);
    }

    // 11. [{lower_accented}{upper_accented}{currency}{numeric}{box}{law}] [{end_punc}] [{start_punc}]
    if has2
        && (m0 & (LOWER_ACCENTED | UPPER_ACCENTED | CURRENCY | NUMERIC | BOX | LAW)) != 0
        && (m1 & END_PUNC) != 0
        && (m2 & START_PUNC) != 0
    {
        return Some(3);
    }

    // 12. [{currency}{numeric}{box}] [{start_punc}]
    if has1 && (m0 & (CURRENCY | NUMERIC | BOX)) != 0 && (m1 & START_PUNC) != 0 {
        return Some(2);
    }

    // 13. [a-z] [{upper_accented}] [{start_punc}{currency}]
    if has2
        && c0.is_ascii_lowercase()
        && (m1 & UPPER_ACCENTED) != 0
        && (m2 & (START_PUNC | CURRENCY)) != 0
    {
        return Some(3);
    }

    // 14. [{box}] [{kaomoji}]
    if has1 && (m0 & BOX) != 0 && (m1 & KAOMOJI) != 0 {
        return Some(2);
    }

    // 15. [{lower_accented}{upper_accented}{currency}{numeric}{start_punc}{end_punc}{law}] [{box}]
    if has1
        && (m0
            & (LOWER_ACCENTED | UPPER_ACCENTED | CURRENCY | NUMERIC | START_PUNC | END_PUNC | LAW))
            != 0
        && (m1 & BOX) != 0
    {
        return Some(2);
    }

    // 16. [{box}] [{end_punc}]
    if has1 && (m0 & BOX) != 0 && (m1 & END_PUNC) != 0 {
        return Some(2);
    }

    // 17. [{lower_accented}{upper_accented}] [{start_punc}{end_punc}] \w
    if has2
        && (m0 & (LOWER_ACCENTED | UPPER_ACCENTED)) != 0
        && (m1 & (START_PUNC | END_PUNC)) != 0
        && is_py_word(c2)
    {
        return Some(3);
    }

    // 18. [Œœ][^A-Za-z]
    if has1 && matches!(c0, 'Œ' | 'œ') && !c1.is_ascii_alphabetic() {
        return Some(2);
    }

    // 19. [{upper_accented}]°
    if has1 && (m0 & UPPER_ACCENTED) != 0 && c1 == '°' {
        return Some(2);
    }

    // 20. [ÂÃÎÐ][€œŠš¢£Ÿž\xa0\xad®©°·»{start_punc}{end_punc}–—´]
    if has1
        && matches!(c0, 'Â' | 'Ã' | 'Î' | 'Ð')
        && ((m1 & (START_PUNC | END_PUNC)) != 0
            || matches!(
                c1,
                '€' | 'œ'
                    | 'Š'
                    | 'š'
                    | '¢'
                    | '£'
                    | 'Ÿ'
                    | 'ž'
                    | '\u{00A0}'
                    | '\u{00AD}'
                    | '®'
                    | '©'
                    | '°'
                    | '·'
                    | '»'
                    | '–'
                    | '—'
                    | '´'
            ))
    {
        return Some(2);
    }

    // 21. × [²³]
    if has1 && c0 == '×' && matches!(c1, '²' | '³') {
        return Some(2);
    }

    // 22. [ØÙ][arabic_second][ØÙ][arabic_second]
    if len >= 4
        && matches!(c0, 'Ø' | 'Ù')
        && is_arabic_second(c1, m1)
        && matches!(c2, 'Ø' | 'Ù')
        && is_arabic_second(chars[(head + 3) & 7], masks[(head + 3) & 7])
    {
        return Some(4);
    }

    // 23. à[²µ¹¼½¾]
    if has1 && c0 == 'à' && matches!(c1, '²' | 'µ' | '¹' | '¼' | '½' | '¾') {
        return Some(2);
    }

    // 24. √[±∂†≠®™´≤≥¥µø]
    if has1
        && c0 == '√'
        && matches!(
            c1,
            '±' | '∂' | '†' | '≠' | '®' | '™' | '´' | '≤' | '≥' | '¥' | 'µ' | 'ø'
        )
    {
        return Some(2);
    }

    // 25. ≈[°¢]
    if has1 && c0 == '≈' && matches!(c1, '°' | '¢') {
        return Some(2);
    }

    // 26. ‚Ä[ìîïòôúùû†°¢π]
    if has2
        && c0 == '‚'
        && c1 == 'Ä'
        && matches!(
            c2,
            'ì' | 'î' | 'ï' | 'ò' | 'ô' | 'ú' | 'ù' | 'û' | '†' | '°' | '¢' | 'π'
        )
    {
        return Some(3);
    }

    // 27. ‚[âó][àä°ê]
    if has2 && c0 == '‚' && matches!(c1, 'â' | 'ó') && matches!(c2, 'à' | 'ä' | '°' | 'ê') {
        return Some(3);
    }

    // 28. вЂ
    if has1 && c0 == 'в' && c1 == 'Ђ' {
        return Some(2);
    }

    // 29. [ВГРС][{c1}{bad}{start_punc}{end_punc}{currency}°µ][ВГРС]
    if has2
        && matches!(c0, 'В' | 'Г' | 'Р' | 'С')
        && ((m1 & (C1 | BAD | START_PUNC | END_PUNC | CURRENCY)) != 0 || matches!(c1, '°' | 'µ'))
        && matches!(c2, 'В' | 'Г' | 'Р' | 'С')
    {
        return Some(3);
    }

    // 30. ГўВЂВ.[A-Za-z ]
    if len >= 7
        && c0 == 'Г'
        && c1 == 'ў'
        && c2 == 'В'
        && chars[(head + 3) & 7] == 'Ђ'
        && chars[(head + 4) & 7] == 'В'
        && chars[(head + 5) & 7] != '\n'
        && {
            let c6 = chars[(head + 6) & 7];
            c6.is_ascii_alphabetic() || c6 == ' '
        }
    {
        return Some(7);
    }

    // 31. Ã[\xa0¡]
    if has1 && c0 == 'Ã' && matches!(c1, '\u{00A0}' | '¡') {
        return Some(2);
    }

    // 32. [a-z]\s?[ÃÂ][ ]
    if c0.is_ascii_lowercase() {
        if len >= 4
            && is_py_whitespace(c1)
            && matches!(c2, 'Ã' | 'Â')
            && chars[(head + 3) & 7] == ' '
        {
            return Some(4);
        }
        if has2 && matches!(c1, 'Ã' | 'Â') && c2 == ' ' {
            return Some(3);
        }
    }

    // 33. ^[ÃÂ][ ]
    if at_start && has1 && matches!(c0, 'Ã' | 'Â') && c1 == ' ' {
        return Some(2);
    }

    // 34. [a-z.,?!{end_punc}] Â [ {start_punc}{end_punc}]
    if has2
        && (c0.is_ascii_lowercase() || matches!(c0, '.' | ',' | '?' | '!') || (m0 & END_PUNC) != 0)
        && c1 == 'Â'
        && (c2 == ' ' || (m2 & (START_PUNC | END_PUNC)) != 0)
    {
        return Some(3);
    }

    // 35. β€[™\xa0Ά\xad®°]
    if has2
        && c0 == 'β'
        && c1 == '€'
        && matches!(c2, '™' | '\u{00A0}' | 'Ά' | '\u{00AD}' | '®' | '°')
    {
        return Some(3);
    }

    // 36. [ΒΓΞΟ][{c1}{bad}{start_punc}{end_punc}{currency}°][ΒΓΞΟ]
    if has2
        && matches!(c0, 'Β' | 'Γ' | 'Ξ' | 'Ο')
        && ((m1 & (C1 | BAD | START_PUNC | END_PUNC | CURRENCY)) != 0 || c1 == '°')
        && matches!(c2, 'Β' | 'Γ' | 'Ξ' | 'Ο')
    {
        return Some(3);
    }

    // 37. ā€
    if has1 && c0 == 'ā' && c1 == '€' {
        return Some(2);
    }

    None
}

#[inline]
fn scan_badness(text: &str, stop_on_first: bool) -> usize {
    if text.is_ascii() {
        return 0;
    }
    let mut win_c = ['\0'; 8];
    let mut win_m = [0u16; 8];
    let mut head = 0usize;
    let mut len = 0usize;
    let mut iter = text.chars();

    while len < 7 {
        if let Some(c) = iter.next() {
            let idx = (head + len) & 7;
            win_c[idx] = c;
            win_m[idx] = cat_mask(c);
            len += 1;
        } else {
            break;
        }
    }

    let mut count = 0usize;
    let mut at_start = true;

    while len > 0 {
        let step = if let Some(m_len) = match_badness_ring(&win_c, &win_m, head, len, at_start) {
            if stop_on_first {
                return 1;
            }
            count += 1;
            m_len
        } else {
            1
        };
        at_start = false;
        head = (head + step) & 7;
        len -= step;

        while len < 7 {
            if let Some(c) = iter.next() {
                let idx = (head + len) & 7;
                win_c[idx] = c;
                win_m[idx] = cat_mask(c);
                len += 1;
            } else {
                break;
            }
        }
    }
    count
}

/// Count unlikely mojibake character sequences in `text` (matching `ftfy.badness.badness`).
pub fn badness(text: &str) -> usize {
    scan_badness(text, false)
}

/// Return true iff `text` looks like it contains mojibake (matching `ftfy.badness.is_bad`).
pub fn is_bad(text: &str) -> bool {
    scan_badness(text, true) > 0
}
