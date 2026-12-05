"""ftfy_rs: pure-Rust drop-in replacement for ftfy (fixes text for you)."""

from __future__ import annotations

import unicodedata
import warnings
from typing import (
    Any,
    BinaryIO,
    Callable,
    Dict,
    Iterator,
    List,
    Literal,
    NamedTuple,
    Optional,
    Sequence,
    TextIO,
    Tuple,
    Union,
)

from ftfy_rs import _core, bad_codecs, badness, chardata, fixes, formatting
from ftfy_rs.badness import is_bad
from ftfy_rs.formatting import display_ljust

__version__ = "0.1.0"

bad_codecs.ok()


class ExplanationStep(NamedTuple):
    """A single transformation step recorded by `fix_and_explain`."""

    action: str
    parameter: str

    def __repr__(self) -> str:
        return repr(tuple(self))


class ExplainedText(NamedTuple):
    """Return value from `fix_and_explain` and `fix_encoding_and_explain`."""

    text: str
    explanation: Optional[List[ExplanationStep]]


FIXERS: Dict[str, Callable[..., Any]] = {
    "unescape_html": fixes.unescape_html,
    "remove_terminal_escapes": fixes.remove_terminal_escapes,
    "restore_byte_a0": fixes.restore_byte_a0,
    "replace_lossy_sequences": fixes.replace_lossy_sequences,
    "decode_inconsistent_utf8": fixes.decode_inconsistent_utf8,
    "fix_c1_controls": fixes.fix_c1_controls,
    "fix_latin_ligatures": fixes.fix_latin_ligatures,
    "fix_character_width": fixes.fix_character_width,
    "uncurl_quotes": fixes.uncurl_quotes,
    "fix_line_breaks": fixes.fix_line_breaks,
    "fix_surrogates": fixes.fix_surrogates,
    "remove_control_chars": fixes.remove_control_chars,
}


class TextFixerConfig(NamedTuple):
    """Configuration options for `fix_text` and related functions."""

    unescape_html: Union[str, bool] = "auto"
    remove_terminal_escapes: bool = True
    fix_encoding: bool = True
    restore_byte_a0: bool = True
    replace_lossy_sequences: bool = True
    decode_inconsistent_utf8: bool = True
    fix_c1_controls: bool = True
    fix_latin_ligatures: bool = True
    fix_character_width: bool = True
    uncurl_quotes: bool = True
    fix_line_breaks: bool = True
    fix_surrogates: bool = True
    remove_control_chars: bool = True
    normalization: Optional[Literal["NFC", "NFD", "NFKC", "NFKD"]] = "NFC"
    max_decode_length: int = 1000000
    explain: bool = True


def _config_from_kwargs(
    config: TextFixerConfig, kwargs: Dict[str, Any]
) -> TextFixerConfig:
    if not kwargs:
        return config
    if "fix_entities" in kwargs:
        warnings.warn(
            "`fix_entities` has been renamed to `unescape_html`",
            DeprecationWarning,
            stacklevel=2,
        )
        kwargs = kwargs.copy()
        kwargs["unescape_html"] = kwargs["fix_entities"]
        del kwargs["fix_entities"]
    return config._replace(**kwargs)


def _unescape_mode(val: Union[str, bool]) -> str:
    if val == "auto":
        return "auto"
    return "true" if val else "false"


BYTES_ERROR_TEXT = """Hey wait, this isn't Unicode.

ftfy is designed to fix problems with text. Treating bytes like they're
interchangeable with Unicode text is usually something that introduces
problems with text.

You should first decode these bytes from the encoding you think they're in.
If you're not sure what encoding they're in:

- First, try to find out. 'utf-8' is a good assumption.
- If the encoding is simply unknowable, try running your bytes through
  ftfy.guess_bytes. As the name implies, this may not always be accurate.

For more information on the distinction between bytes and text, read the
Python Unicode HOWTO:

    http://docs.python.org/3/howto/unicode.html
"""


def fix_text(
    text: str, config: Optional[TextFixerConfig] = None, **kwargs: Any
) -> str:
    """Fix mojibake and Unicode glitches in `text`."""
    if isinstance(text, bytes):
        raise UnicodeError(BYTES_ERROR_TEXT)
    if config is None and not kwargs:
        return _core.fix_text(text)

    if config is None:
        config = TextFixerConfig(explain=False)
    config = _config_from_kwargs(config, kwargs)
    return _core.fix_text(
        text,
        unescape_html=_unescape_mode(config.unescape_html),
        remove_terminal_escapes=config.remove_terminal_escapes,
        fix_encoding=config.fix_encoding,
        restore_byte_a0=config.restore_byte_a0,
        replace_lossy_sequences=config.replace_lossy_sequences,
        decode_inconsistent_utf8=config.decode_inconsistent_utf8,
        fix_c1_controls=config.fix_c1_controls,
        fix_latin_ligatures=config.fix_latin_ligatures,
        fix_character_width=config.fix_character_width,
        uncurl_quotes=config.uncurl_quotes,
        fix_line_breaks=config.fix_line_breaks,
        fix_surrogates=config.fix_surrogates,
        remove_control_chars=config.remove_control_chars,
        normalization=config.normalization,
        max_decode_length=config.max_decode_length,
    )


def fix_text_batch(
    texts: Sequence[str],
    config: Optional[TextFixerConfig] = None,
    **kwargs: Any,
) -> List[str]:
    """High-throughput batch variant of `fix_text` that releases the Python GIL in Rust."""
    text_list = list(texts)
    for item in text_list:
        if isinstance(item, bytes):
            raise UnicodeError(BYTES_ERROR_TEXT)
    if config is None and not kwargs:
        return _core.fix_text_batch(text_list)

    if config is None:
        config = TextFixerConfig(explain=False)
    config = _config_from_kwargs(config, kwargs)
    return _core.fix_text_batch(
        text_list,
        unescape_html=_unescape_mode(config.unescape_html),
        remove_terminal_escapes=config.remove_terminal_escapes,
        fix_encoding=config.fix_encoding,
        restore_byte_a0=config.restore_byte_a0,
        replace_lossy_sequences=config.replace_lossy_sequences,
        decode_inconsistent_utf8=config.decode_inconsistent_utf8,
        fix_c1_controls=config.fix_c1_controls,
        fix_latin_ligatures=config.fix_latin_ligatures,
        fix_character_width=config.fix_character_width,
        uncurl_quotes=config.uncurl_quotes,
        fix_line_breaks=config.fix_line_breaks,
        fix_surrogates=config.fix_surrogates,
        remove_control_chars=config.remove_control_chars,
        normalization=config.normalization,
        max_decode_length=config.max_decode_length,
    )


def fix_and_explain(
    text: str, config: Optional[TextFixerConfig] = None, **kwargs: Any
) -> ExplainedText:
    """Fix `text` as a single segment and return `ExplainedText(text, explanation)`."""
    if isinstance(text, bytes):
        raise UnicodeError(BYTES_ERROR_TEXT)
    if config is None and not kwargs:
        fixed, raw_steps = _core.fix_and_explain(text)
    else:
        if config is None:
            config = TextFixerConfig()
        config = _config_from_kwargs(config, kwargs)
        fixed, raw_steps = _core.fix_and_explain(
            text,
            unescape_html=_unescape_mode(config.unescape_html),
            remove_terminal_escapes=config.remove_terminal_escapes,
            fix_encoding=config.fix_encoding,
            restore_byte_a0=config.restore_byte_a0,
            replace_lossy_sequences=config.replace_lossy_sequences,
            decode_inconsistent_utf8=config.decode_inconsistent_utf8,
            fix_c1_controls=config.fix_c1_controls,
            fix_latin_ligatures=config.fix_latin_ligatures,
            fix_character_width=config.fix_character_width,
            uncurl_quotes=config.uncurl_quotes,
            fix_line_breaks=config.fix_line_breaks,
            fix_surrogates=config.fix_surrogates,
            remove_control_chars=config.remove_control_chars,
            normalization=config.normalization,
            max_decode_length=config.max_decode_length,
            explain=config.explain,
        )

    steps = (
        [ExplanationStep(a, p) for a, p in raw_steps]
        if raw_steps is not None
        else None
    )
    return ExplainedText(fixed, steps)


def fix_encoding_and_explain(
    text: str, config: Optional[TextFixerConfig] = None, **kwargs: Any
) -> ExplainedText:
    """Apply only encoding-repair steps and return `ExplainedText(text, explanation)`."""
    if isinstance(text, bytes):
        raise UnicodeError(BYTES_ERROR_TEXT)
    if config is None and not kwargs:
        fixed, raw_steps = _core.fix_encoding_and_explain(text)
    else:
        if config is None:
            config = TextFixerConfig()
        config = _config_from_kwargs(config, kwargs)
        fixed, raw_steps = _core.fix_encoding_and_explain(
            text,
            fix_encoding=config.fix_encoding,
            restore_byte_a0=config.restore_byte_a0,
            replace_lossy_sequences=config.replace_lossy_sequences,
            decode_inconsistent_utf8=config.decode_inconsistent_utf8,
            fix_c1_controls=config.fix_c1_controls,
        )
    return ExplainedText(fixed, [ExplanationStep(a, p) for a, p in raw_steps])


def fix_encoding(
    text: str, config: Optional[TextFixerConfig] = None, **kwargs: Any
) -> str:
    """Apply only the encoding-fixing steps of ftfy to `text`."""
    if isinstance(text, bytes):
        raise UnicodeError(BYTES_ERROR_TEXT)
    if config is None and not kwargs:
        return _core.fix_encoding(text)
    if config is None:
        config = TextFixerConfig(explain=False)
    config = _config_from_kwargs(config, kwargs)
    return _core.fix_encoding(
        text,
        fix_encoding=config.fix_encoding,
        restore_byte_a0=config.restore_byte_a0,
        replace_lossy_sequences=config.replace_lossy_sequences,
        decode_inconsistent_utf8=config.decode_inconsistent_utf8,
        fix_c1_controls=config.fix_c1_controls,
    )


ftfy = fix_text


def fix_text_segment(
    text: str, config: Optional[TextFixerConfig] = None, **kwargs: Any
) -> str:
    """Fix text as a single segment, discarding explanation."""
    if isinstance(text, bytes):
        raise UnicodeError(BYTES_ERROR_TEXT)
    if config is None and not kwargs:
        return _core.fix_text_segment(text)
    if config is None:
        config = TextFixerConfig(explain=False)
    config = _config_from_kwargs(config, kwargs)
    return _core.fix_text_segment(
        text,
        unescape_html=_unescape_mode(config.unescape_html),
        remove_terminal_escapes=config.remove_terminal_escapes,
        fix_encoding=config.fix_encoding,
        restore_byte_a0=config.restore_byte_a0,
        replace_lossy_sequences=config.replace_lossy_sequences,
        decode_inconsistent_utf8=config.decode_inconsistent_utf8,
        fix_c1_controls=config.fix_c1_controls,
        fix_latin_ligatures=config.fix_latin_ligatures,
        fix_character_width=config.fix_character_width,
        uncurl_quotes=config.uncurl_quotes,
        fix_line_breaks=config.fix_line_breaks,
        fix_surrogates=config.fix_surrogates,
        remove_control_chars=config.remove_control_chars,
        normalization=config.normalization,
        max_decode_length=config.max_decode_length,
    )


def fix_file(
    input_file: Union[TextIO, BinaryIO],
    encoding: Optional[str] = None,
    config: Optional[TextFixerConfig] = None,
    **kwargs: Any,
) -> Iterator[str]:
    """Stream-fix lines from a text or binary file object."""
    if config is None:
        config = TextFixerConfig(explain=False)
    config = _config_from_kwargs(config, kwargs)

    for line in input_file:
        if isinstance(line, bytes):
            if encoding is None:
                line, encoding = guess_bytes(line)
            else:
                line = line.decode(encoding)
        if config.unescape_html == "auto" and "<" in line:
            config = config._replace(unescape_html=False)
        yield fix_text_segment(line, config)


def guess_bytes(bstring: bytes) -> Tuple[str, str]:
    """Heuristically decode `bstring` and return `(decoded_text, encoding_name)`."""
    if isinstance(bstring, str):
        raise UnicodeError(
            "This string was already decoded as Unicode. You should pass "
            "bytes to guess_bytes, not Unicode."
        )
    return _core.guess_bytes(bstring)


def apply_plan(text: str, plan: Sequence[Tuple[str, str]]) -> str:
    """Apply an explanation plan produced by `fix_and_explain` to `text`."""
    obj: Any = text
    for operation, encoding in plan:
        if operation == "encode":
            obj = obj.encode(encoding)
        elif operation == "decode":
            obj = obj.decode(encoding)
        elif operation in ("transcode", "apply"):
            if encoding in FIXERS:
                obj = FIXERS[encoding](obj)
            else:
                raise ValueError(f"Unknown function to apply: {encoding}")
        elif operation == "normalize":
            obj = unicodedata.normalize(encoding, obj)
        else:
            raise ValueError(f"Unknown plan step: {operation}")
    return str(obj)


def explain_unicode(text: str) -> None:
    """Print codepoint, glyph, Unicode category, and name for each char in `text`."""
    for char in text:
        if char.isprintable():
            display = char
        else:
            display = char.encode("unicode-escape").decode("ascii")
        print(
            "U+{code:04X}  {display} [{category}] {name}".format(
                display=display_ljust(display, 7),
                code=ord(char),
                category=unicodedata.category(char),
                name=unicodedata.name(char, "<unknown>"),
            )
        )


__all__ = [
    "BYTES_ERROR_TEXT",
    "ExplainedText",
    "ExplanationStep",
    "FIXERS",
    "TextFixerConfig",
    "__version__",
    "apply_plan",
    "bad_codecs",
    "badness",
    "chardata",
    "display_ljust",
    "explain_unicode",
    "fix_and_explain",
    "fix_encoding",
    "fix_encoding_and_explain",
    "fix_file",
    "fix_text",
    "fix_text_batch",
    "fix_text_segment",
    "fixes",
    "formatting",
    "ftfy",
    "guess_bytes",
    "is_bad",
]
