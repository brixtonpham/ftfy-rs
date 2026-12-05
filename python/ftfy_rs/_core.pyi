from typing import List, Optional, Sequence, Tuple

def fix_text(
    text: str,
    unescape_html: str = "auto",
    remove_terminal_escapes: bool = True,
    fix_encoding: bool = True,
    restore_byte_a0: bool = True,
    replace_lossy_sequences: bool = True,
    decode_inconsistent_utf8: bool = True,
    fix_c1_controls: bool = True,
    fix_latin_ligatures: bool = True,
    fix_character_width: bool = True,
    uncurl_quotes: bool = True,
    fix_line_breaks: bool = True,
    fix_surrogates: bool = True,
    remove_control_chars: bool = True,
    normalization: Optional[str] = "NFC",
    max_decode_length: int = 1000000,
) -> str: ...

def fix_text_segment(
    text: str,
    unescape_html: str = "auto",
    remove_terminal_escapes: bool = True,
    fix_encoding: bool = True,
    restore_byte_a0: bool = True,
    replace_lossy_sequences: bool = True,
    decode_inconsistent_utf8: bool = True,
    fix_c1_controls: bool = True,
    fix_latin_ligatures: bool = True,
    fix_character_width: bool = True,
    uncurl_quotes: bool = True,
    fix_line_breaks: bool = True,
    fix_surrogates: bool = True,
    remove_control_chars: bool = True,
    normalization: Optional[str] = "NFC",
    max_decode_length: int = 1000000,
) -> str: ...

def fix_and_explain(
    text: str,
    unescape_html: str = "auto",
    remove_terminal_escapes: bool = True,
    fix_encoding: bool = True,
    restore_byte_a0: bool = True,
    replace_lossy_sequences: bool = True,
    decode_inconsistent_utf8: bool = True,
    fix_c1_controls: bool = True,
    fix_latin_ligatures: bool = True,
    fix_character_width: bool = True,
    uncurl_quotes: bool = True,
    fix_line_breaks: bool = True,
    fix_surrogates: bool = True,
    remove_control_chars: bool = True,
    normalization: Optional[str] = "NFC",
    max_decode_length: int = 1000000,
    explain: bool = True,
) -> Tuple[str, Optional[List[Tuple[str, str]]]]: ...

def fix_encoding(
    text: str,
    fix_encoding: bool = True,
    restore_byte_a0: bool = True,
    replace_lossy_sequences: bool = True,
    decode_inconsistent_utf8: bool = True,
    fix_c1_controls: bool = True,
) -> str: ...

def fix_encoding_and_explain(
    text: str,
    fix_encoding: bool = True,
    restore_byte_a0: bool = True,
    replace_lossy_sequences: bool = True,
    decode_inconsistent_utf8: bool = True,
    fix_c1_controls: bool = True,
) -> Tuple[str, List[Tuple[str, str]]]: ...

def fix_text_batch(
    texts: Sequence[str],
    unescape_html: str = "auto",
    remove_terminal_escapes: bool = True,
    fix_encoding: bool = True,
    restore_byte_a0: bool = True,
    replace_lossy_sequences: bool = True,
    decode_inconsistent_utf8: bool = True,
    fix_c1_controls: bool = True,
    fix_latin_ligatures: bool = True,
    fix_character_width: bool = True,
    uncurl_quotes: bool = True,
    fix_line_breaks: bool = True,
    fix_surrogates: bool = True,
    remove_control_chars: bool = True,
    normalization: Optional[str] = "NFC",
    max_decode_length: int = 1000000,
) -> List[str]: ...

def is_bad(text: str) -> bool: ...
def badness_score(text: str) -> int: ...
def possible_encoding(text: str, encoding: str) -> bool: ...
def guess_bytes(bstring: bytes) -> Tuple[str, str]: ...
def unescape_html(text: str) -> str: ...
def remove_terminal_escapes(text: str) -> str: ...
def uncurl_quotes(text: str) -> str: ...
def fix_latin_ligatures(text: str) -> str: ...
def fix_character_width(text: str) -> str: ...
def fix_line_breaks(text: str) -> str: ...
def fix_surrogates(text: str) -> str: ...
def remove_control_chars(text: str) -> str: ...
def remove_bom(text: str) -> str: ...
def restore_byte_a0(byts: bytes) -> bytes: ...
def replace_lossy_sequences(byts: bytes) -> bytes: ...
def decode_inconsistent_utf8(text: str) -> str: ...
def fix_c1_controls(text: str) -> str: ...
def character_width(ch: str) -> int: ...
def monospaced_width(text: str) -> int: ...
def display_ljust(text: str, width: int, fillchar: str = " ") -> str: ...
def display_rjust(text: str, width: int, fillchar: str = " ") -> str: ...
def display_center(text: str, width: int, fillchar: str = " ") -> str: ...
def normalize_unicode(text: str, form: str) -> str: ...
