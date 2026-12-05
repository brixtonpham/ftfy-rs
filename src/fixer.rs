//! Core ftfy pipeline: `fix_text`, `fix_text_segment`, `fix_and_explain`,
//! `fix_encoding`, `fix_encoding_and_explain`, `apply_plan`, and `fix_text_batch`.

use std::borrow::Cow;

use crate::badness::is_bad;
use crate::codecs::{
    decode_utf8_variants, decode_windows_1252_strict, CharmapEncoding, CHARMAP_ENCODINGS,
};
use crate::fixes::{
    decode_inconsistent_utf8, fix_c1_controls, fix_character_width, fix_latin_ligatures,
    fix_line_breaks, has_altered_utf8, remove_control_chars, remove_terminal_escapes,
    replace_lossy_sequences, restore_byte_a0, uncurl_quotes, unescape_html,
};
use crate::normalize::{normalize, NormForm};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnescapeHtml {
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFixerConfig {
    pub unescape_html: UnescapeHtml,
    pub remove_terminal_escapes: bool,
    pub fix_encoding: bool,
    pub restore_byte_a0: bool,
    pub replace_lossy_sequences: bool,
    pub decode_inconsistent_utf8: bool,
    pub fix_c1_controls: bool,
    pub fix_latin_ligatures: bool,
    pub fix_character_width: bool,
    pub uncurl_quotes: bool,
    pub fix_line_breaks: bool,
    pub fix_surrogates: bool,
    pub remove_control_chars: bool,
    pub normalization: Option<NormForm>,
    pub max_decode_length: usize,
    pub explain: bool,
}

impl Default for TextFixerConfig {
    fn default() -> Self {
        Self {
            unescape_html: UnescapeHtml::Auto,
            remove_terminal_escapes: true,
            fix_encoding: true,
            restore_byte_a0: true,
            replace_lossy_sequences: true,
            decode_inconsistent_utf8: true,
            fix_c1_controls: true,
            fix_latin_ligatures: true,
            fix_character_width: true,
            uncurl_quotes: true,
            fix_line_breaks: true,
            fix_surrogates: true,
            remove_control_chars: true,
            normalization: Some(NormForm::Nfc),
            max_decode_length: 1_000_000,
            explain: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplanationStep {
    pub action: String,
    pub parameter: String,
}

impl ExplanationStep {
    pub fn new(action: &str, parameter: &str) -> Self {
        Self {
            action: action.to_owned(),
            parameter: parameter.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainedText {
    pub text: String,
    pub explanation: Option<Vec<ExplanationStep>>,
}

/// Fast single-pass check: if `text` is ASCII and contains no trigger byte for
/// any enabled fixer, then the entire fixing pipeline is guaranteed to be a no-op.
#[inline]
fn is_clean_ascii_noop(text: &str, config: &TextFixerConfig) -> bool {
    if !text.is_ascii() {
        return false;
    }
    let check_amp = config.unescape_html != UnescapeHtml::Off;
    let check_cr = config.fix_line_breaks;
    let check_esc = config.remove_terminal_escapes;
    let check_ctrl = config.remove_control_chars;

    for &b in text.as_bytes() {
        if check_amp && b == b'&' {
            return false;
        }
        if check_cr && b == b'\r' {
            return false;
        }
        if check_esc && b == 0x1B {
            return false;
        }
        if check_ctrl && matches!(b, 0x00..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F) {
            return false;
        }
    }
    true
}

/// Single-pass bitmask of character features present in a segment, allowing
/// unchanged character-level fixers to be skipped in O(1).
const FLAG_AMP: u16 = 1 << 0;
const FLAG_ESC: u16 = 1 << 1;
const FLAG_LINE_BREAK: u16 = 1 << 2;
const FLAG_CTRL: u16 = 1 << 3;
const FLAG_C1: u16 = 1 << 4;
const FLAG_QUOTE: u16 = 1 << 5;
const FLAG_LIGATURE: u16 = 1 << 6;
const FLAG_WIDTH: u16 = 1 << 7;
const FLAG_NON_ASCII: u16 = 1 << 8;

#[inline]
fn scan_segment_flags(text: &str) -> u16 {
    let mut flags = 0u16;
    if text.is_ascii() {
        for &b in text.as_bytes() {
            match b {
                b'&' => flags |= FLAG_AMP,
                0x1B => flags |= FLAG_ESC | FLAG_CTRL,
                b'\r' => flags |= FLAG_LINE_BREAK,
                0x00..=0x08 | 0x0B | 0x0E..=0x1A | 0x1C..=0x1F | 0x7F => flags |= FLAG_CTRL,
                _ => {}
            }
        }
        return flags;
    }
    flags |= FLAG_NON_ASCII;
    for c in text.chars() {
        let cp = c as u32;
        if cp < 0x80 {
            match cp as u8 {
                b'&' => flags |= FLAG_AMP,
                0x1B => flags |= FLAG_ESC | FLAG_CTRL,
                b'\r' => flags |= FLAG_LINE_BREAK,
                0x00..=0x08 | 0x0B | 0x0E..=0x1A | 0x1C..=0x1F | 0x7F => flags |= FLAG_CTRL,
                _ => {}
            }
        } else if cp <= 0x9F {
            flags |= FLAG_C1;
            if cp == 0x85 {
                flags |= FLAG_LINE_BREAK;
            }
        } else {
            match cp {
                0x02BC | 0x2018..=0x201F => flags |= FLAG_QUOTE,
                0x0132 | 0x0133 | 0x0149 | 0x01C4..=0x01CC | 0x01F1..=0x01F3 | 0xFB00..=0xFB06 => {
                    flags |= FLAG_LIGATURE
                }
                0x2028 | 0x2029 => flags |= FLAG_LINE_BREAK,
                0x206A..=0x206F | 0xFEFF | 0xFFF9..=0xFFFC => flags |= FLAG_CTRL,
                0x3000 | 0xFF01..=0xFFEF => flags |= FLAG_WIDTH,
                _ => {}
            }
        }
    }
    flags
}

/// Perform one step of encoding repair (`_fix_encoding_one_step_and_explain`).
pub fn fix_encoding_one_step_and_explain(
    text: &str,
    config: &TextFixerConfig,
) -> (String, Vec<ExplanationStep>) {
    if text.is_empty() || text.is_ascii() || !is_bad(text) {
        return (text.to_owned(), Vec::new());
    }

    let mut latin1_possible = false;
    let mut encoded_bytes: Vec<u8> = Vec::with_capacity(text.len());

    for encoding in CHARMAP_ENCODINGS {
        if encoding.try_encode_into(text, &mut encoded_bytes) {
            if encoding == CharmapEncoding::Latin1 {
                latin1_possible = true;
            }
            let mut transcode_steps: Vec<ExplanationStep> = Vec::new();

            // Check altered UTF-8 (space replacing 0xA0), skipping macroman
            if config.restore_byte_a0
                && encoding != CharmapEncoding::MacRoman
                && has_altered_utf8(&encoded_bytes)
            {
                let replaced = restore_byte_a0(&encoded_bytes);
                if replaced != encoded_bytes {
                    transcode_steps.push(ExplanationStep::new("transcode", "restore_byte_a0"));
                    encoded_bytes = replaced;
                }
            }

            // Replace lossy sequences on sloppy-* encodings
            if config.replace_lossy_sequences && encoding.is_sloppy() {
                let replaced = replace_lossy_sequences(&encoded_bytes);
                if replaced.as_ref() != encoded_bytes.as_slice() {
                    transcode_steps
                        .push(ExplanationStep::new("transcode", "replace_lossy_sequences"));
                    encoded_bytes = replaced.into_owned();
                }
            }

            let use_variants = encoded_bytes.contains(&0xED) || encoded_bytes.contains(&0xC0);
            let decoded = if use_variants {
                decode_utf8_variants(&encoded_bytes)
            } else {
                std::str::from_utf8(&encoded_bytes).ok().map(str::to_owned)
            };

            if let Some(fixed) = decoded {
                let decoding = if use_variants {
                    "utf-8-variants"
                } else {
                    "utf-8"
                };
                let mut steps = Vec::with_capacity(2 + transcode_steps.len());
                steps.push(ExplanationStep::new("encode", encoding.name()));
                steps.extend(transcode_steps);
                steps.push(ExplanationStep::new("decode", decoding));
                return (fixed, steps);
            }
        }
    }

    // Embedded inconsistent UTF-8 mojibake (single-pass; returns Borrowed if unchanged)
    if config.decode_inconsistent_utf8 {
        if let Cow::Owned(fixed) = decode_inconsistent_utf8(text) {
            if fixed != text {
                return (
                    fixed,
                    vec![ExplanationStep::new("apply", "decode_inconsistent_utf8")],
                );
            }
        }
    }

    // Latin-1 mistaken for Windows-1252
    if latin1_possible && CharmapEncoding::Latin1.try_encode_into(text, &mut encoded_bytes) {
        if let Some(fixed) = decode_windows_1252_strict(&encoded_bytes) {
            if fixed != text {
                return (
                    fixed,
                    vec![
                        ExplanationStep::new("encode", "latin-1"),
                        ExplanationStep::new("decode", "windows-1252"),
                    ],
                );
            }
        }
    }

    // Individual C1 control characters
    if config.fix_c1_controls && text.chars().any(|c| (0x80..=0x9F).contains(&(c as u32))) {
        let fixed = fix_c1_controls(text);
        return (
            fixed.into_owned(),
            vec![ExplanationStep::new("transcode", "fix_c1_controls")],
        );
    }

    (text.to_owned(), Vec::new())
}

/// Apply all encoding-fixing steps and return the fixed string + explanation.
pub fn fix_encoding_and_explain(text: &str, config: &TextFixerConfig) -> ExplainedText {
    if !config.fix_encoding {
        return ExplainedText {
            text: text.to_owned(),
            explanation: Some(Vec::new()),
        };
    }

    if text.is_empty() || text.is_ascii() {
        return ExplainedText {
            text: text.to_owned(),
            explanation: Some(Vec::new()),
        };
    }

    let mut current = text.to_owned();
    let mut plan_so_far: Vec<ExplanationStep> = Vec::new();
    loop {
        let (next, plan) = fix_encoding_one_step_and_explain(&current, config);
        plan_so_far.extend(plan);
        if next == current {
            return ExplainedText {
                text: current,
                explanation: Some(plan_so_far),
            };
        }
        current = next;
    }
}

/// Apply just the encoding-fixing steps, discarding explanation.
pub fn fix_encoding_with_config(text: &str, config: &TextFixerConfig) -> String {
    if !config.fix_encoding || text.is_empty() || text.is_ascii() {
        return text.to_owned();
    }
    let mut current = Cow::Borrowed(text);
    loop {
        let (next, _) = fix_encoding_one_step_and_explain(&current, config);
        if next == current.as_ref() {
            return current.into_owned();
        }
        current = Cow::Owned(next);
    }
}

/// Apply just the encoding-fixing steps with default config.
pub fn fix_encoding(text: &str) -> String {
    fix_encoding_with_config(text, &TextFixerConfig::default())
}

#[inline]
fn apply_step_cow<'a, F>(
    enabled: bool,
    name: &str,
    current: Cow<'a, str>,
    steps: &mut Option<Vec<ExplanationStep>>,
    changed: &mut bool,
    f: F,
) -> Cow<'a, str>
where
    F: Fn(&str) -> Cow<'_, str>,
{
    if !enabled {
        return current;
    }
    let fixed = f(&current);
    match fixed {
        Cow::Borrowed(_) => current,
        Cow::Owned(new_text) => {
            if new_text != current.as_ref() {
                *changed = true;
                if let Some(ref mut s) = steps {
                    s.push(ExplanationStep::new("apply", name));
                }
                Cow::Owned(new_text)
            } else {
                current
            }
        }
    }
}

/// Core single-segment pipeline returning `Cow::Borrowed` when unchanged.
fn fix_segment_core<'a>(
    text: &'a str,
    config: &TextFixerConfig,
    want_explain: bool,
) -> (Cow<'a, str>, Option<Vec<ExplanationStep>>) {
    let mut cfg = config.clone();
    if cfg.unescape_html == UnescapeHtml::Auto && text.as_bytes().contains(&b'<') {
        cfg.unescape_html = UnescapeHtml::Off;
    }

    let mut steps = if want_explain { Some(Vec::new()) } else { None };

    // Fast path for clean ASCII strings
    if is_clean_ascii_noop(text, &cfg) {
        return (Cow::Borrowed(text), steps);
    }

    let mut current: Cow<'a, str> = Cow::Borrowed(text);
    loop {
        let mut changed = false;
        let mut flags = scan_segment_flags(&current);
        let mut rescan_needed = false;

        if cfg.unescape_html != UnescapeHtml::Off && (flags & FLAG_AMP) != 0 {
            let prev_changed = changed;
            current = apply_step_cow(
                true,
                "unescape_html",
                current,
                &mut steps,
                &mut changed,
                unescape_html,
            );
            if changed != prev_changed {
                rescan_needed = true;
            }
        }

        if cfg.fix_encoding
            && !current.is_empty()
            && (rescan_needed || (flags & FLAG_NON_ASCII) != 0)
        {
            if let Some(ref mut s) = steps {
                let res = fix_encoding_and_explain(&current, &cfg);
                if let Some(enc_steps) = res.explanation {
                    s.extend(enc_steps);
                }
                if res.text != current.as_ref() {
                    changed = true;
                    rescan_needed = true;
                    current = Cow::Owned(res.text);
                }
            } else if is_bad(&current) {
                let fixed = fix_encoding_with_config(&current, &cfg);
                if fixed != current.as_ref() {
                    changed = true;
                    rescan_needed = true;
                    current = Cow::Owned(fixed);
                }
            }
        }

        if rescan_needed {
            flags = scan_segment_flags(&current);
        }

        if cfg.fix_c1_controls && (flags & FLAG_C1) != 0 {
            let prev = changed;
            current = apply_step_cow(
                true,
                "fix_c1_controls",
                current,
                &mut steps,
                &mut changed,
                fix_c1_controls,
            );
            if changed != prev {
                flags |= FLAG_QUOTE;
            }
        }
        if cfg.fix_latin_ligatures && (flags & FLAG_LIGATURE) != 0 {
            let prev = changed;
            current = apply_step_cow(
                true,
                "fix_latin_ligatures",
                current,
                &mut steps,
                &mut changed,
                fix_latin_ligatures,
            );
            if changed != prev {
                flags |= FLAG_QUOTE;
            }
        }
        if cfg.fix_character_width && (flags & FLAG_WIDTH) != 0 {
            current = apply_step_cow(
                true,
                "fix_character_width",
                current,
                &mut steps,
                &mut changed,
                fix_character_width,
            );
        }
        if cfg.uncurl_quotes && (flags & FLAG_QUOTE) != 0 {
            current = apply_step_cow(
                true,
                "uncurl_quotes",
                current,
                &mut steps,
                &mut changed,
                uncurl_quotes,
            );
        }
        if cfg.fix_line_breaks && (flags & FLAG_LINE_BREAK) != 0 {
            current = apply_step_cow(
                true,
                "fix_line_breaks",
                current,
                &mut steps,
                &mut changed,
                fix_line_breaks,
            );
        }
        if cfg.remove_terminal_escapes && (flags & FLAG_ESC) != 0 {
            current = apply_step_cow(
                true,
                "remove_terminal_escapes",
                current,
                &mut steps,
                &mut changed,
                remove_terminal_escapes,
            );
        }
        if cfg.remove_control_chars && (flags & FLAG_CTRL) != 0 {
            current = apply_step_cow(
                true,
                "remove_control_chars",
                current,
                &mut steps,
                &mut changed,
                remove_control_chars,
            );
        }

        if let Some(form) = cfg.normalization {
            if (flags & FLAG_NON_ASCII) != 0 {
                let normed = normalize(&current, form);
                if let Cow::Owned(new_text) = normed {
                    if new_text != current.as_ref() {
                        changed = true;
                        if let Some(ref mut s) = steps {
                            s.push(ExplanationStep::new("normalize", form.as_str()));
                        }
                        current = Cow::Owned(new_text);
                    }
                }
            }
        }

        if !changed {
            return (current, steps);
        }
    }
}

/// Fix a single segment of text and return fixed text + optional explanation.
pub fn fix_and_explain(text: &str, config: &TextFixerConfig) -> ExplainedText {
    let (fixed, steps) = fix_segment_core(text, config, config.explain);
    ExplainedText {
        text: fixed.into_owned(),
        explanation: steps,
    }
}

/// Fast-path segment fixer when `explain` is false.
fn fix_segment_no_explain<'a>(segment: &'a str, cfg: &TextFixerConfig) -> Cow<'a, str> {
    fix_segment_core(segment, cfg, false).0
}

/// Find the byte end of the next segment (at `\n` inclusive, or `max_decode_length` codepoints).
fn next_segment_end(text: &str, start: usize, max_decode_length: usize) -> usize {
    let rest = &text[start..];
    let nl_rel = rest
        .as_bytes()
        .iter()
        .position(|&b| b == b'\n')
        .map(|p| p + 1);
    let candidate_rel = nl_rel.unwrap_or(rest.len());
    let candidate = &rest[..candidate_rel];

    // Fast path: UTF-8 byte length >= char count, so if byte len <= max_decode_length,
    // char count is definitely <= max_decode_length.
    if candidate.len() <= max_decode_length {
        return start + candidate_rel;
    }

    // Walk up to `max_decode_length` codepoints
    for (count, (byte_idx, _)) in candidate.char_indices().enumerate() {
        if count == max_decode_length {
            return start + byte_idx;
        }
    }
    start + candidate_rel
}

/// Fix full text in line-based segments (`ftfy.fix_text`).
pub fn fix_text<'a>(text: &'a str, config: &TextFixerConfig) -> Cow<'a, str> {
    if text.is_empty() {
        return Cow::Borrowed(text);
    }

    // Whole-document fast path: clean ASCII text needs zero splitting or allocation!
    if is_clean_ascii_noop(text, config) {
        return Cow::Borrowed(text);
    }

    let mut cfg = config.clone();
    cfg.explain = false;
    let max_len = cfg.max_decode_length.max(1);

    let mut out: Option<String> = None;
    let mut pos = 0usize;
    let n = text.len();

    while pos < n {
        let end = next_segment_end(text, pos, max_len);
        let segment = &text[pos..end];

        if cfg.unescape_html == UnescapeHtml::Auto && segment.as_bytes().contains(&b'<') {
            cfg.unescape_html = UnescapeHtml::Off;
        }

        let fixed = fix_segment_no_explain(segment, &cfg);
        match fixed {
            Cow::Borrowed(_) => {
                if let Some(ref mut buf) = out {
                    buf.push_str(segment);
                }
            }
            Cow::Owned(fixed_str) => {
                let buf = out.get_or_insert_with(|| {
                    let mut s = String::with_capacity(n);
                    s.push_str(&text[..pos]);
                    s
                });
                buf.push_str(&fixed_str);
            }
        }
        pos = end;
    }

    match out {
        None => Cow::Borrowed(text),
        Some(buf) => Cow::Owned(buf),
    }
}

/// Fix a single segment, discarding explanation (`ftfy.fix_text_segment`).
pub fn fix_text_segment(text: &str, config: &TextFixerConfig) -> String {
    let mut cfg = config.clone();
    cfg.explain = false;
    if cfg.unescape_html == UnescapeHtml::Auto && text.as_bytes().contains(&b'<') {
        cfg.unescape_html = UnescapeHtml::Off;
    }
    fix_segment_no_explain(text, &cfg).into_owned()
}

/// Batch-fix a slice of strings with the given configuration.
/// Uses bounded stdlib `std::thread::scope` parallelism for large batches (>= 256 items).
pub fn fix_text_batch(texts: &[String], config: &TextFixerConfig) -> Vec<String> {
    let n = texts.len();
    if n < 256 {
        return texts
            .iter()
            .map(|t| fix_text(t, config).into_owned())
            .collect();
    }
    let workers = std::thread::available_parallelism()
        .map(|p| p.get().min(4))
        .unwrap_or(1);
    if workers <= 1 {
        return texts
            .iter()
            .map(|t| fix_text(t, config).into_owned())
            .collect();
    }
    let chunk_size = n.div_ceil(workers);
    let mut results: Vec<Vec<String>> = Vec::with_capacity(workers);
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(workers);
        for chunk in texts.chunks(chunk_size) {
            handles.push(s.spawn(move || {
                chunk
                    .iter()
                    .map(|t| fix_text(t, config).into_owned())
                    .collect::<Vec<String>>()
            }));
        }
        for h in handles {
            results.push(h.join().expect("fix_text_batch worker panicked"));
        }
    });
    let mut out = Vec::with_capacity(n);
    for mut part in results {
        out.append(&mut part);
    }
    out
}
