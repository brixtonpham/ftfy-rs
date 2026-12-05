//! Monospaced terminal display width & justification matching `ftfy.formatting`.

use crate::fixes::remove_terminal_escapes;
use crate::normalize::{normalize, NormForm};
use crate::tables::{WCWIDTH_WIDE_RANGES, WCWIDTH_ZERO_RANGES};

#[inline]
fn in_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges
        .binary_search_by(|&(start, end)| {
            if cp < start {
                std::cmp::Ordering::Greater
            } else if cp > end {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Terminal cell width of a single character (`0`, `1`, `2`, or `-1` for control chars).
pub fn character_width(ch: char) -> i32 {
    let cp = ch as u32;
    if cp == 0 {
        return 0;
    }
    if cp < 0x20 || (0x7F..0xA0).contains(&cp) {
        return -1;
    }
    if in_ranges(WCWIDTH_ZERO_RANGES, cp) {
        return 0;
    }
    if in_ranges(WCWIDTH_WIDE_RANGES, cp) {
        return 2;
    }
    1
}

/// Terminal display width of `text` (returns `-1` if any non-printable control char is present).
pub fn monospaced_width(text: &str) -> i32 {
    let nfc = normalize(text, NormForm::Nfc);
    let cleaned = remove_terminal_escapes(&nfc);
    let mut total: i32 = 0;
    for ch in cleaned.chars() {
        let w = character_width(ch);
        if w < 0 {
            return -1;
        }
        total += w;
    }
    total
}

fn validate_fillchar(fillchar: &str) -> Result<char, &'static str> {
    let mut chars = fillchar.chars();
    let ch = match (chars.next(), chars.next()) {
        (Some(c), None) => c,
        _ => return Err("The padding character must have display width 1"),
    };
    if character_width(ch) != 1 {
        return Err("The padding character must have display width 1");
    }
    Ok(ch)
}

pub fn display_ljust(text: &str, width: usize, fillchar: &str) -> Result<String, &'static str> {
    let fill = validate_fillchar(fillchar)?;
    let text_width = monospaced_width(text);
    if text_width == -1 {
        return Ok(text.to_owned());
    }
    let padding = width.saturating_sub(text_width as usize);
    let mut out = String::with_capacity(text.len() + padding * fill.len_utf8());
    out.push_str(text);
    for _ in 0..padding {
        out.push(fill);
    }
    Ok(out)
}

pub fn display_rjust(text: &str, width: usize, fillchar: &str) -> Result<String, &'static str> {
    let fill = validate_fillchar(fillchar)?;
    let text_width = monospaced_width(text);
    if text_width == -1 {
        return Ok(text.to_owned());
    }
    let padding = width.saturating_sub(text_width as usize);
    let mut out = String::with_capacity(text.len() + padding * fill.len_utf8());
    for _ in 0..padding {
        out.push(fill);
    }
    out.push_str(text);
    Ok(out)
}

pub fn display_center(text: &str, width: usize, fillchar: &str) -> Result<String, &'static str> {
    let fill = validate_fillchar(fillchar)?;
    let text_width = monospaced_width(text);
    if text_width == -1 {
        return Ok(text.to_owned());
    }
    let padding = width.saturating_sub(text_width as usize);
    let left_padding = padding / 2;
    let right_padding = padding - left_padding;
    let mut out = String::with_capacity(text.len() + padding * fill.len_utf8());
    for _ in 0..left_padding {
        out.push(fill);
    }
    out.push_str(text);
    for _ in 0..right_padding {
        out.push(fill);
    }
    Ok(out)
}
