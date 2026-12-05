"""Individual text fixers matching `ftfy.fixes`, backed by Rust."""

from __future__ import annotations

import codecs
import re
import warnings
from typing import Any, List, Match, Tuple

import ftfy_rs
from ftfy_rs import _core

ANSI_RE = re.compile("\033\\[((?:\\d|;)*)([a-zA-Z])")
SURROGATE_RE = re.compile("[\ud800-\udfff]")
SURROGATE_PAIR_RE = re.compile("[\ud800-\udbff][\udc00-\udfff]")
A_GRAVE_WORD_RE = re.compile(b"\xc3 (?! |quele|quela|quilo|s )")

ESCAPE_SEQUENCE_RE = re.compile(
    r"""
    ( \\U........      # 8-digit hex escapes
    | \\u....          # 4-digit hex escapes
    | \\x..            # 2-digit hex escapes
    | \\[0-7]{1,3}     # Octal escapes
    | \\N\{[^}]+\}     # Unicode characters by name
    | \\[\\'"abfnrtv]  # Single-character escapes
    )""",
    re.UNICODE | re.VERBOSE,
)


def fix_encoding_and_explain(text: str) -> Any:
    """Deprecated copy of `ftfy.fix_encoding_and_explain()`."""
    warnings.warn(
        "`fix_encoding_and_explain()` has moved to the main module of ftfy.",
        DeprecationWarning,
        stacklevel=2,
    )
    return ftfy_rs.fix_encoding_and_explain(text)


def fix_encoding(text: str) -> str:
    """Deprecated copy of `ftfy.fix_encoding()`."""
    warnings.warn(
        "`fix_encoding()` has moved to the main module of ftfy.",
        DeprecationWarning,
        stacklevel=2,
    )
    return ftfy_rs.fix_encoding(text)


def apply_plan(text: str, plan: List[Tuple[str, str]]) -> str:
    """Deprecated copy of `ftfy.apply_plan()`."""
    warnings.warn(
        "`apply_plan()` has moved to the main module of ftfy.",
        DeprecationWarning,
        stacklevel=2,
    )
    return ftfy_rs.apply_plan(text, plan)


def unescape_html(text: str) -> str:
    """Decode HTML entities and character references."""
    return _core.unescape_html(text)


def remove_terminal_escapes(text: str) -> str:
    """Strip ANSI terminal escape sequences."""
    return _core.remove_terminal_escapes(text)


def uncurl_quotes(text: str) -> str:
    """Replace curly quotation marks with straight equivalents."""
    return _core.uncurl_quotes(text)


def fix_latin_ligatures(text: str) -> str:
    """Replace single-character Latin ligatures with their constituent letters."""
    return _core.fix_latin_ligatures(text)


def fix_character_width(text: str) -> str:
    """Replace halfwidth and fullwidth characters with standard-width equivalents."""
    return _core.fix_character_width(text)


def fix_line_breaks(text: str) -> str:
    """Convert CRLF, CR, U+2028, U+2029, and U+0085 line breaks to `\\n`."""
    return _core.fix_line_breaks(text)


def convert_surrogate_pair(match: Match[str]) -> str:
    """Convert a matched UTF-16 surrogate pair to a single codepoint."""
    pair = match.group(0)
    codept = 0x10000 + (ord(pair[0]) - 0xD800) * 0x400 + (ord(pair[1]) - 0xDC00)
    return chr(codept)


def fix_surrogates(text: str) -> str:
    """Replace UTF-16 surrogate codepoints with paired characters or U+FFFD."""
    return _core.fix_surrogates(text)


def remove_control_chars(text: str) -> str:
    """Remove unintended control characters."""
    return _core.remove_control_chars(text)


def remove_bom(text: str) -> str:
    """Remove leading U+FEFF byte-order mark(s)."""
    return _core.remove_bom(text)


def decode_escapes(text: str) -> str:
    """Decode backslashed Python string literal escape sequences."""
    if "\\" not in text:
        return text

    def decode_match(match: Match[str]) -> str:
        return codecs.decode(match.group(0), "unicode-escape")

    return ESCAPE_SEQUENCE_RE.sub(decode_match, text)


def restore_byte_a0(byts: bytes) -> bytes:
    """Restore byte 0xA0 from ASCII spaces inside UTF-8 mojibake."""
    return _core.restore_byte_a0(byts)


def replace_lossy_sequences(byts: bytes) -> bytes:
    """Replace lossy UTF-8 sequences with UTF-8 U+FFFD."""
    return _core.replace_lossy_sequences(byts)


def decode_inconsistent_utf8(text: str) -> str:
    """Decode embedded UTF-8 mojibake inside mixed-encoding strings."""
    return _core.decode_inconsistent_utf8(text)


def fix_c1_controls(text: str) -> str:
    """Replace C1 control characters U+0080..U+009F with Windows-1252 equivalents."""
    return _core.fix_c1_controls(text)
