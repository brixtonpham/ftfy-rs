#![forbid(unsafe_code)]

//! Pure-Rust, zero-dependency drop-in replacement for Python `ftfy`.

pub mod badness;
pub mod codecs;
pub mod fixer;
pub mod fixes;
pub mod formatting;
pub mod normalize;
mod tables;

pub use badness::{badness, is_bad};
pub use codecs::{guess_bytes, possible_encoding, CharmapEncoding, CHARMAP_ENCODINGS};
pub use fixer::{
    fix_and_explain, fix_encoding, fix_encoding_and_explain, fix_encoding_one_step_and_explain,
    fix_encoding_with_config, fix_text, fix_text_batch, fix_text_segment, ExplainedText,
    ExplanationStep, TextFixerConfig, UnescapeHtml,
};
pub use normalize::{normalize, NormForm};

#[cfg(feature = "python")]
mod py_bindings {
    use std::borrow::Cow;

    use pyo3::exceptions::{PyKeyError, PyUnicodeDecodeError, PyValueError};
    use pyo3::prelude::*;
    use pyo3::types::{PyBytes, PyString};

    use crate::{badness, codecs, fixer, fixes, formatting, normalize};

    fn parse_unescape_html(mode: &str) -> PyResult<fixer::UnescapeHtml> {
        match mode {
            "auto" => Ok(fixer::UnescapeHtml::Auto),
            "true" => Ok(fixer::UnescapeHtml::On),
            "false" => Ok(fixer::UnescapeHtml::Off),
            _ => Err(PyValueError::new_err(format!(
                "invalid unescape_html mode: {mode:?}"
            ))),
        }
    }

    fn parse_normalization(norm: Option<&str>) -> PyResult<Option<normalize::NormForm>> {
        match norm {
            None => Ok(None),
            Some(s) => normalize::NormForm::parse(s)
                .map(Some)
                .ok_or_else(|| PyValueError::new_err(format!("invalid normalization form: {s:?}"))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_config(
        unescape_html: &str,
        remove_terminal_escapes: bool,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
        fix_latin_ligatures: bool,
        fix_character_width: bool,
        uncurl_quotes: bool,
        fix_line_breaks: bool,
        fix_surrogates: bool,
        remove_control_chars: bool,
        normalization: Option<&str>,
        max_decode_length: usize,
        explain: bool,
    ) -> PyResult<fixer::TextFixerConfig> {
        Ok(fixer::TextFixerConfig {
            unescape_html: parse_unescape_html(unescape_html)?,
            remove_terminal_escapes,
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            fix_latin_ligatures,
            fix_character_width,
            uncurl_quotes,
            fix_line_breaks,
            fix_surrogates,
            remove_control_chars,
            normalization: parse_normalization(normalization)?,
            max_decode_length,
            explain,
        })
    }

    fn extract_wtf8(text: &Bound<'_, PyString>) -> PyResult<Vec<u8>> {
        let encoded = text.call_method1("encode", ("utf-8", "surrogatepass"))?;
        let py_bytes = encoded.cast::<PyBytes>()?;
        Ok(py_bytes.as_bytes().to_vec())
    }

    #[pyfunction]
    #[pyo3(signature = (
        text,
        unescape_html="auto",
        remove_terminal_escapes=true,
        fix_encoding=true,
        restore_byte_a0=true,
        replace_lossy_sequences=true,
        decode_inconsistent_utf8=true,
        fix_c1_controls=true,
        fix_latin_ligatures=true,
        fix_character_width=true,
        uncurl_quotes=true,
        fix_line_breaks=true,
        fix_surrogates=true,
        remove_control_chars=true,
        normalization=Some("NFC"),
        max_decode_length=1_000_000,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn fix_text(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
        unescape_html: &str,
        remove_terminal_escapes: bool,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
        fix_latin_ligatures: bool,
        fix_character_width: bool,
        uncurl_quotes: bool,
        fix_line_breaks: bool,
        fix_surrogates: bool,
        remove_control_chars: bool,
        normalization: Option<&str>,
        max_decode_length: usize,
    ) -> PyResult<Py<PyString>> {
        let cfg = build_config(
            unescape_html,
            remove_terminal_escapes,
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            fix_latin_ligatures,
            fix_character_width,
            uncurl_quotes,
            fix_line_breaks,
            fix_surrogates,
            remove_control_chars,
            normalization,
            max_decode_length,
            false,
        )?;

        if let Ok(s) = text.to_cow() {
            match fixer::fix_text(&s, &cfg) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            let wtf8 = extract_wtf8(text)?;
            if cfg.fix_surrogates {
                let (clean, _) = fixes::fix_surrogates_wtf8(&wtf8);
                let fixed = fixer::fix_text(&clean, &cfg);
                Ok(PyString::new(py, &fixed).unbind())
            } else {
                Ok(text.clone().unbind())
            }
        }
    }

    #[pyfunction]
    #[pyo3(signature = (
        text,
        unescape_html="auto",
        remove_terminal_escapes=true,
        fix_encoding=true,
        restore_byte_a0=true,
        replace_lossy_sequences=true,
        decode_inconsistent_utf8=true,
        fix_c1_controls=true,
        fix_latin_ligatures=true,
        fix_character_width=true,
        uncurl_quotes=true,
        fix_line_breaks=true,
        fix_surrogates=true,
        remove_control_chars=true,
        normalization=Some("NFC"),
        max_decode_length=1_000_000,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn fix_text_segment(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
        unescape_html: &str,
        remove_terminal_escapes: bool,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
        fix_latin_ligatures: bool,
        fix_character_width: bool,
        uncurl_quotes: bool,
        fix_line_breaks: bool,
        fix_surrogates: bool,
        remove_control_chars: bool,
        normalization: Option<&str>,
        max_decode_length: usize,
    ) -> PyResult<Py<PyString>> {
        let cfg = build_config(
            unescape_html,
            remove_terminal_escapes,
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            fix_latin_ligatures,
            fix_character_width,
            uncurl_quotes,
            fix_line_breaks,
            fix_surrogates,
            remove_control_chars,
            normalization,
            max_decode_length,
            false,
        )?;

        if let Ok(s) = text.to_cow() {
            let fixed = fixer::fix_text_segment(&s, &cfg);
            if fixed == s.as_ref() {
                Ok(text.clone().unbind())
            } else {
                Ok(PyString::new(py, &fixed).unbind())
            }
        } else {
            let wtf8 = extract_wtf8(text)?;
            if cfg.fix_surrogates {
                let (clean, _) = fixes::fix_surrogates_wtf8(&wtf8);
                let fixed = fixer::fix_text_segment(&clean, &cfg);
                Ok(PyString::new(py, &fixed).unbind())
            } else {
                Ok(text.clone().unbind())
            }
        }
    }

    type ExplainResult = (Py<PyString>, Option<Vec<(String, String)>>);

    #[pyfunction]
    #[pyo3(signature = (
        text,
        unescape_html="auto",
        remove_terminal_escapes=true,
        fix_encoding=true,
        restore_byte_a0=true,
        replace_lossy_sequences=true,
        decode_inconsistent_utf8=true,
        fix_c1_controls=true,
        fix_latin_ligatures=true,
        fix_character_width=true,
        uncurl_quotes=true,
        fix_line_breaks=true,
        fix_surrogates=true,
        remove_control_chars=true,
        normalization=Some("NFC"),
        max_decode_length=1_000_000,
        explain=true,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn fix_and_explain(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
        unescape_html: &str,
        remove_terminal_escapes: bool,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
        fix_latin_ligatures: bool,
        fix_character_width: bool,
        uncurl_quotes: bool,
        fix_line_breaks: bool,
        fix_surrogates: bool,
        remove_control_chars: bool,
        normalization: Option<&str>,
        max_decode_length: usize,
        explain: bool,
    ) -> PyResult<ExplainResult> {
        let cfg = build_config(
            unescape_html,
            remove_terminal_escapes,
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            fix_latin_ligatures,
            fix_character_width,
            uncurl_quotes,
            fix_line_breaks,
            fix_surrogates,
            remove_control_chars,
            normalization,
            max_decode_length,
            explain,
        )?;

        if let Ok(s) = text.to_cow() {
            let res = fixer::fix_and_explain(&s, &cfg);
            let py_str = if res.text == s.as_ref() {
                text.clone().unbind()
            } else {
                PyString::new(py, &res.text).unbind()
            };
            let steps = res.explanation.map(|v| {
                v.into_iter()
                    .map(|step| (step.action, step.parameter))
                    .collect()
            });
            Ok((py_str, steps))
        } else {
            let wtf8 = extract_wtf8(text)?;
            if cfg.fix_surrogates {
                let (clean, had_surrogates) = fixes::fix_surrogates_wtf8(&wtf8);
                let res = fixer::fix_and_explain(&clean, &cfg);
                let steps = res.explanation.map(|mut v| {
                    if had_surrogates {
                        v.insert(0, fixer::ExplanationStep::new("apply", "fix_surrogates"));
                    }
                    v.into_iter()
                        .map(|step| (step.action, step.parameter))
                        .collect()
                });
                Ok((PyString::new(py, &res.text).unbind(), steps))
            } else {
                let steps = if explain { Some(Vec::new()) } else { None };
                Ok((text.clone().unbind(), steps))
            }
        }
    }

    type EncodingExplainResult = (Py<PyString>, Vec<(String, String)>);

    #[pyfunction]
    #[pyo3(signature = (
        text,
        fix_encoding=true,
        restore_byte_a0=true,
        replace_lossy_sequences=true,
        decode_inconsistent_utf8=true,
        fix_c1_controls=true,
    ))]
    fn fix_encoding_and_explain(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
    ) -> PyResult<EncodingExplainResult> {
        let cfg = fixer::TextFixerConfig {
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            ..fixer::TextFixerConfig::default()
        };
        if let Ok(s) = text.to_cow() {
            let res = fixer::fix_encoding_and_explain(&s, &cfg);
            let py_str = if res.text == s.as_ref() {
                text.clone().unbind()
            } else {
                PyString::new(py, &res.text).unbind()
            };
            let steps = res
                .explanation
                .unwrap_or_default()
                .into_iter()
                .map(|step| (step.action, step.parameter))
                .collect();
            Ok((py_str, steps))
        } else {
            Ok((text.clone().unbind(), Vec::new()))
        }
    }

    #[pyfunction]
    #[pyo3(signature = (
        text,
        fix_encoding=true,
        restore_byte_a0=true,
        replace_lossy_sequences=true,
        decode_inconsistent_utf8=true,
        fix_c1_controls=true,
    ))]
    fn fix_encoding(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
    ) -> PyResult<Py<PyString>> {
        let cfg = fixer::TextFixerConfig {
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            explain: false,
            ..fixer::TextFixerConfig::default()
        };
        if let Ok(s) = text.to_cow() {
            let fixed = fixer::fix_encoding_with_config(&s, &cfg);
            if fixed == s.as_ref() {
                Ok(text.clone().unbind())
            } else {
                Ok(PyString::new(py, &fixed).unbind())
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    #[pyo3(signature = (
        texts,
        unescape_html="auto",
        remove_terminal_escapes=true,
        fix_encoding=true,
        restore_byte_a0=true,
        replace_lossy_sequences=true,
        decode_inconsistent_utf8=true,
        fix_c1_controls=true,
        fix_latin_ligatures=true,
        fix_character_width=true,
        uncurl_quotes=true,
        fix_line_breaks=true,
        fix_surrogates=true,
        remove_control_chars=true,
        normalization=Some("NFC"),
        max_decode_length=1_000_000,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn fix_text_batch(
        py: Python<'_>,
        texts: Vec<Bound<'_, PyString>>,
        unescape_html: &str,
        remove_terminal_escapes: bool,
        fix_encoding: bool,
        restore_byte_a0: bool,
        replace_lossy_sequences: bool,
        decode_inconsistent_utf8: bool,
        fix_c1_controls: bool,
        fix_latin_ligatures: bool,
        fix_character_width: bool,
        uncurl_quotes: bool,
        fix_line_breaks: bool,
        fix_surrogates: bool,
        remove_control_chars: bool,
        normalization: Option<&str>,
        max_decode_length: usize,
    ) -> PyResult<Vec<Py<PyString>>> {
        let cfg = build_config(
            unescape_html,
            remove_terminal_escapes,
            fix_encoding,
            restore_byte_a0,
            replace_lossy_sequences,
            decode_inconsistent_utf8,
            fix_c1_controls,
            fix_latin_ligatures,
            fix_character_width,
            uncurl_quotes,
            fix_line_breaks,
            fix_surrogates,
            remove_control_chars,
            normalization,
            max_decode_length,
            false,
        )?;

        let total = texts.len();
        let mut rust_texts: Vec<String> = Vec::with_capacity(total);
        let mut passthrough: Vec<(usize, Py<PyString>)> = Vec::new();

        for (idx, item) in texts.iter().enumerate() {
            if let Ok(s) = item.to_cow() {
                rust_texts.push(s.into_owned());
            } else if cfg.fix_surrogates {
                let wtf8 = extract_wtf8(item)?;
                let (clean, _) = fixes::fix_surrogates_wtf8(&wtf8);
                rust_texts.push(clean);
            } else {
                passthrough.push((idx, item.clone().unbind()));
            }
        }

        let fixed = py.detach(move || fixer::fix_text_batch(&rust_texts, &cfg));

        if passthrough.is_empty() {
            Ok(fixed
                .into_iter()
                .map(|s| PyString::new(py, &s).unbind())
                .collect())
        } else {
            let mut out: Vec<Py<PyString>> = Vec::with_capacity(total);
            let mut fixed_iter = fixed.into_iter();
            let mut pass_iter = passthrough.into_iter().peekable();
            for idx in 0..total {
                if pass_iter.peek().is_some_and(|(p_idx, _)| *p_idx == idx) {
                    if let Some((_, orig)) = pass_iter.next() {
                        out.push(orig);
                    }
                } else if let Some(s) = fixed_iter.next() {
                    out.push(PyString::new(py, &s).unbind());
                }
            }
            Ok(out)
        }
    }

    #[pyfunction]
    fn is_bad(text: &Bound<'_, PyString>) -> bool {
        match text.to_cow() {
            Ok(s) => badness::is_bad(&s),
            Err(_) => false,
        }
    }

    #[pyfunction]
    fn badness_score(text: &Bound<'_, PyString>) -> usize {
        match text.to_cow() {
            Ok(s) => badness::badness(&s),
            Err(_) => 0,
        }
    }

    #[pyfunction]
    fn possible_encoding(text: &Bound<'_, PyString>, encoding: &str) -> PyResult<bool> {
        let Ok(s) = text.to_cow() else {
            return Ok(false);
        };
        codecs::possible_encoding(&s, encoding).map_err(PyKeyError::new_err)
    }

    #[pyfunction]
    fn guess_bytes(bstring: &[u8]) -> PyResult<(String, String)> {
        codecs::guess_bytes(bstring)
            .map(|(s, enc)| (s, enc.to_owned()))
            .map_err(|msg| PyUnicodeDecodeError::new_err(format!("Failed to decode bytes: {msg}")))
    }

    #[pyfunction]
    fn unescape_html(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::unescape_html(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn remove_terminal_escapes(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
    ) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::remove_terminal_escapes(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn uncurl_quotes(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::uncurl_quotes(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn fix_latin_ligatures(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::fix_latin_ligatures(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn fix_character_width(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::fix_character_width(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn fix_line_breaks(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::fix_line_breaks(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn fix_surrogates(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if text.to_cow().is_ok() {
            // Valid UTF-8 cannot contain UTF-16 surrogates
            return Ok(text.clone().unbind());
        }
        let wtf8 = extract_wtf8(text)?;
        let (fixed, _) = fixes::fix_surrogates_wtf8(&wtf8);
        Ok(PyString::new(py, &fixed).unbind())
    }

    #[pyfunction]
    fn remove_control_chars(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::remove_control_chars(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn remove_bom(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            let trimmed = fixes::remove_bom(&s);
            if trimmed.len() == s.len() {
                Ok(text.clone().unbind())
            } else {
                Ok(PyString::new(py, trimmed).unbind())
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn restore_byte_a0(py: Python<'_>, byts: &[u8]) -> Py<PyBytes> {
        let out = fixes::restore_byte_a0(byts);
        PyBytes::new(py, &out).unbind()
    }

    #[pyfunction]
    fn replace_lossy_sequences(py: Python<'_>, byts: &[u8]) -> Py<PyBytes> {
        let out = fixes::replace_lossy_sequences(byts);
        PyBytes::new(py, &out).unbind()
    }

    #[pyfunction]
    fn decode_inconsistent_utf8(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
    ) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::decode_inconsistent_utf8(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn fix_c1_controls(py: Python<'_>, text: &Bound<'_, PyString>) -> PyResult<Py<PyString>> {
        if let Ok(s) = text.to_cow() {
            match fixes::fix_c1_controls(&s) {
                Cow::Borrowed(_) => Ok(text.clone().unbind()),
                Cow::Owned(fixed) => Ok(PyString::new(py, &fixed).unbind()),
            }
        } else {
            Ok(text.clone().unbind())
        }
    }

    #[pyfunction]
    fn character_width(ch: &str) -> PyResult<i32> {
        let mut chars = ch.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(formatting::character_width(c)),
            _ => Err(PyValueError::new_err(
                "character_width expects a single-character string",
            )),
        }
    }

    #[pyfunction]
    fn monospaced_width(text: &str) -> i32 {
        formatting::monospaced_width(text)
    }

    #[pyfunction]
    #[pyo3(signature = (text, width, fillchar=" "))]
    fn display_ljust(text: &str, width: usize, fillchar: &str) -> PyResult<String> {
        formatting::display_ljust(text, width, fillchar).map_err(PyValueError::new_err)
    }

    #[pyfunction]
    #[pyo3(signature = (text, width, fillchar=" "))]
    fn display_rjust(text: &str, width: usize, fillchar: &str) -> PyResult<String> {
        formatting::display_rjust(text, width, fillchar).map_err(PyValueError::new_err)
    }

    #[pyfunction]
    #[pyo3(signature = (text, width, fillchar=" "))]
    fn display_center(text: &str, width: usize, fillchar: &str) -> PyResult<String> {
        formatting::display_center(text, width, fillchar).map_err(PyValueError::new_err)
    }

    #[pyfunction]
    fn normalize_unicode(
        py: Python<'_>,
        text: &Bound<'_, PyString>,
        form: &str,
    ) -> PyResult<Py<PyString>> {
        let norm = normalize::NormForm::parse(form).ok_or_else(|| {
            PyValueError::new_err(format!("invalid normalization form: {form:?}"))
        })?;
        let s = text.to_cow()?;
        match normalize::normalize(&s, norm) {
            Cow::Borrowed(_) => Ok(text.clone().unbind()),
            Cow::Owned(out) => Ok(PyString::new(py, &out).unbind()),
        }
    }

    #[pymodule]
    pub fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(fix_text, m)?)?;
        m.add_function(wrap_pyfunction!(fix_text_segment, m)?)?;
        m.add_function(wrap_pyfunction!(fix_and_explain, m)?)?;
        m.add_function(wrap_pyfunction!(fix_encoding, m)?)?;
        m.add_function(wrap_pyfunction!(fix_encoding_and_explain, m)?)?;
        m.add_function(wrap_pyfunction!(fix_text_batch, m)?)?;
        m.add_function(wrap_pyfunction!(is_bad, m)?)?;
        m.add_function(wrap_pyfunction!(badness_score, m)?)?;
        m.add_function(wrap_pyfunction!(possible_encoding, m)?)?;
        m.add_function(wrap_pyfunction!(guess_bytes, m)?)?;
        m.add_function(wrap_pyfunction!(unescape_html, m)?)?;
        m.add_function(wrap_pyfunction!(remove_terminal_escapes, m)?)?;
        m.add_function(wrap_pyfunction!(uncurl_quotes, m)?)?;
        m.add_function(wrap_pyfunction!(fix_latin_ligatures, m)?)?;
        m.add_function(wrap_pyfunction!(fix_character_width, m)?)?;
        m.add_function(wrap_pyfunction!(fix_line_breaks, m)?)?;
        m.add_function(wrap_pyfunction!(fix_surrogates, m)?)?;
        m.add_function(wrap_pyfunction!(remove_control_chars, m)?)?;
        m.add_function(wrap_pyfunction!(remove_bom, m)?)?;
        m.add_function(wrap_pyfunction!(restore_byte_a0, m)?)?;
        m.add_function(wrap_pyfunction!(replace_lossy_sequences, m)?)?;
        m.add_function(wrap_pyfunction!(decode_inconsistent_utf8, m)?)?;
        m.add_function(wrap_pyfunction!(fix_c1_controls, m)?)?;
        m.add_function(wrap_pyfunction!(character_width, m)?)?;
        m.add_function(wrap_pyfunction!(monospaced_width, m)?)?;
        m.add_function(wrap_pyfunction!(display_ljust, m)?)?;
        m.add_function(wrap_pyfunction!(display_rjust, m)?)?;
        m.add_function(wrap_pyfunction!(display_center, m)?)?;
        m.add_function(wrap_pyfunction!(normalize_unicode, m)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classic_mojibake() {
        let cfg = TextFixerConfig::default();
        assert_eq!(fix_text("âœ” No problems", &cfg), "✔ No problems");
        assert_eq!(
            fix_text("&macr;\\_(ã\u{0083}\u{0084})_/&macr;", &cfg),
            "¯\\_(ツ)_/¯"
        );
        assert_eq!(fix_text("ＬＯＵＤ　ＮＯＩＳＥＳ", &cfg), "LOUD NOISES");
        assert_eq!(
            fix_text("Broken text&hellip; it&#x2019;s ﬂubberiﬁc!", &cfg),
            "Broken text… it's flubberific!"
        );
        let nfkc_cfg = TextFixerConfig {
            normalization: Some(NormForm::Nfkc),
            ..TextFixerConfig::default()
        };
        assert_eq!(
            fix_text("Broken text&hellip; it&#x2019;s ﬂubberiﬁc!", &nfkc_cfg),
            "Broken text... it's flubberific!"
        );
    }

    #[test]
    fn test_clean_fast_path() {
        let cfg = TextFixerConfig::default();
        let input = "Clean ASCII document with zero issues.\nSecond line here.\n";
        let result = fix_text(input, &cfg);
        assert!(matches!(result, std::borrow::Cow::Borrowed(_)));
        assert_eq!(result, input);
    }

    #[test]
    fn test_utf8_variants_cesu8_and_null() {
        let bytes = b"\xed\xa0\xbd\xed\xb8\x8d \xc0\x80";
        assert_eq!(
            codecs::decode_utf8_variants(bytes).as_deref(),
            Some("😍 \0")
        );
    }

    #[test]
    fn test_explain_steps() {
        let res = fix_encoding_and_explain("sÃ³", &TextFixerConfig::default());
        assert_eq!(res.text, "só");
        assert_eq!(
            res.explanation,
            Some(vec![
                ExplanationStep::new("encode", "latin-1"),
                ExplanationStep::new("decode", "utf-8"),
            ])
        );
    }

    #[test]
    fn test_restore_byte_a0() {
        let res = fix_encoding_and_explain("voilÃ le travail", &TextFixerConfig::default());
        assert_eq!(res.text, "voilà le travail");
        assert_eq!(
            res.explanation,
            Some(vec![
                ExplanationStep::new("encode", "latin-1"),
                ExplanationStep::new("transcode", "restore_byte_a0"),
                ExplanationStep::new("decode", "utf-8"),
            ])
        );
    }

    #[test]
    fn test_formatting_widths() {
        assert_eq!(formatting::character_width('車'), 2);
        assert_eq!(formatting::character_width('A'), 1);
        assert_eq!(formatting::character_width('\u{200D}'), 0);
        assert_eq!(formatting::character_width('\n'), -1);
        assert_eq!(formatting::monospaced_width("ちゃぶ台返し"), 12);
        assert_eq!(formatting::monospaced_width("owl\u{00AD}flavored"), 11);
        assert_eq!(formatting::monospaced_width("\x1b[34mblue\x1b[m"), 4);
        assert_eq!(
            formatting::monospaced_width(
                "\u{110b}\u{1175}\u{11b8}\u{1102}\u{1175}\u{1103}\u{1161}"
            ),
            6
        );
    }

    #[test]
    fn test_normalize_hangul_and_combining() {
        assert_eq!(normalize("e\u{0301}", NormForm::Nfc), "é");
        assert_eq!(normalize("é", NormForm::Nfd), "e\u{0301}");
        assert_eq!(normalize("\u{1100}\u{1161}", NormForm::Nfc), "가");
        assert_eq!(normalize("가", NormForm::Nfd), "\u{1100}\u{1161}");
        assert_eq!(normalize("…", NormForm::Nfkc), "...");
    }

    #[test]
    fn test_surrogates_wtf8() {
        // \ud83d\udca9 -> 💩
        let wtf8 = b"\xed\xa0\xbd\xed\xb2\xa9";
        let (fixed, changed) = fixes::fix_surrogates_wtf8(wtf8);
        assert!(changed);
        assert_eq!(fixed, "💩");

        // Reversed ->
        let reversed = b"\xed\xb2\xa9\xed\xa0\xbd";
        let (fixed2, changed2) = fixes::fix_surrogates_wtf8(reversed);
        assert!(changed2);
        assert_eq!(fixed2, "\u{FFFD}\u{FFFD}");
    }
}
