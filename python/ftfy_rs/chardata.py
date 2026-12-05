"""Character data tables and encoding detectors matching `ftfy.chardata`."""

from __future__ import annotations

import html
import html.entities
import itertools
import re
import unicodedata
from typing import Any, Dict, List

from ftfy_rs import _core, bad_codecs

bad_codecs.ok()

CHARMAP_ENCODINGS: List[str] = [
    "latin-1",
    "sloppy-windows-1252",
    "sloppy-windows-1251",
    "sloppy-windows-1250",
    "sloppy-windows-1253",
    "sloppy-windows-1254",
    "sloppy-windows-1257",
    "iso-8859-2",
    "macroman",
    "cp437",
]

SINGLE_QUOTE_RE = re.compile("[\u02bc\u2018-\u201b]")
DOUBLE_QUOTE_RE = re.compile("[\u201c-\u201f]")
HTML_ENTITY_RE = re.compile(r"&#?[0-9A-Za-z]{1,24};")
C1_CONTROL_RE = re.compile(r"[\x80-\x9f]")

ALTERED_UTF8_RE = re.compile(
    b"[\xc2\xc3\xc5\xce\xd0\xd9][ ]"
    b"|[\xe2\xe3][ ][\x80-\x84\x86-\x9f\xa1-\xbf]"
    b"|[\xe0-\xe3][\x80-\x84\x86-\x9f\xa1-\xbf][ ]"
    b"|[\xf0][ ][\x80-\xbf][\x80-\xbf]"
    b"|[\xf0][\x80-\xbf][ ][\x80-\xbf]"
    b"|[\xf0][\x80-\xbf][\x80-\xbf][ ]"
)

LOSSY_UTF8_RE = re.compile(
    b"[\xc2-\xdf][\x1a]"
    b"|[\xc2-\xc3][?]"
    b"|\xed[\xa0-\xaf][\x1a?]\xed[\xb0-\xbf][\x1a?\x80-\xbf]"
    b"|\xed[\xa0-\xaf][\x1a?\x80-\xbf]\xed[\xb0-\xbf][\x1a?]"
    b"|[\xe0-\xef][\x1a?][\x1a\x80-\xbf]"
    b"|[\xe0-\xef][\x1a\x80-\xbf][\x1a?]"
    b"|[\xf0-\xf4][\x1a?][\x1a\x80-\xbf][\x1a\x80-\xbf]"
    b"|[\xf0-\xf4][\x1a\x80-\xbf][\x1a?][\x1a\x80-\xbf]"
    b"|[\xf0-\xf4][\x1a\x80-\xbf][\x1a\x80-\xbf][\x1a?]"
    b"|\x1a"
)

LIGATURES: Dict[int, str] = {
    ord("Ĳ"): "IJ",
    ord("ĳ"): "ij",
    ord("ŉ"): "ʼn",
    ord("Ǳ"): "DZ",
    ord("ǲ"): "Dz",
    ord("ǳ"): "dz",
    ord("Ǆ"): "DŽ",
    ord("ǅ"): "Dž",
    ord("ǆ"): "dž",
    ord("Ǉ"): "LJ",
    ord("ǈ"): "Lj",
    ord("ǉ"): "lj",
    ord("Ǌ"): "NJ",
    ord("ǋ"): "Nj",
    ord("ǌ"): "nj",
    ord("ﬀ"): "ff",
    ord("ﬁ"): "fi",
    ord("ﬂ"): "fl",
    ord("ﬃ"): "ffi",
    ord("ﬄ"): "ffl",
    ord("ﬅ"): "ſt",
    ord("ﬆ"): "st",
}


def _build_control_char_mapping() -> Dict[int, None]:
    control_chars: Dict[int, None] = {}
    for i in itertools.chain(
        range(0x00, 0x09),
        [0x0B],
        range(0x0E, 0x20),
        [0x7F],
        range(0x206A, 0x2070),
        [0xFEFF],
        range(0xFFF9, 0xFFFD),
    ):
        control_chars[i] = None
    return control_chars


CONTROL_CHARS: Dict[int, None] = _build_control_char_mapping()


def _build_regexes() -> Dict[str, Any]:
    encoding_regexes: Dict[str, Any] = {"ascii": re.compile("^[\x00-\x7f]*$")}
    for encoding in CHARMAP_ENCODINGS:
        byte_range = bytes(list(range(0x80, 0x100)) + [0x1A])
        charlist = byte_range.decode(encoding)
        encoding_regexes[encoding] = re.compile(f"^[\x00-\x19\x1b-\x7f{charlist}]*$")
    return encoding_regexes


def _build_html_entities() -> Dict[str, str]:
    entities: Dict[str, str] = {}
    for name, char in html.entities.html5.items():
        if name.endswith(";"):
            entities["&" + name] = char
            if name == name.lower():
                name_upper = name.upper()
                entity_upper = "&" + name_upper
                if html.unescape(entity_upper) == entity_upper:
                    entities[entity_upper] = char.upper()
    return entities


def _build_width_map() -> Dict[int, str]:
    width_map: Dict[int, str] = {0x3000: " "}
    for i in range(0xFF01, 0xFFF0):
        char = chr(i)
        alternate = unicodedata.normalize("NFKC", char)
        if alternate != char:
            width_map[i] = alternate
    return width_map


def _build_utf8_clues() -> Dict[str, str]:
    # Derived identically from the 6 Latin-1-like charmaps in ftfy
    encodings = [
        "latin-1",
        "sloppy-windows-1252",
        "sloppy-windows-1251",
        "sloppy-windows-1250",
        "sloppy-windows-1253",
        "sloppy-windows-1254",
        "sloppy-windows-1257",
    ]

    def collect(byte_vals: List[int]) -> str:
        chars = set()
        for enc in encodings:
            for b in byte_vals:
                ch = bytes([b]).decode(enc)
                if ord(ch) >= 0x80:
                    chars.add(ch)
        return "".join(sorted(chars))

    cont_strict = collect(list(range(0x80, 0xC0)))
    exclude_strict = set(" \u2013\u2014\u2015\u2018\u2019\u201a\u201c\u201d\u201e\u2022\u2026")
    return {
        "utf8_first_of_2": collect(list(range(0xC2, 0xE0))),
        "utf8_first_of_3": collect(list(range(0xE0, 0xF0))),
        "utf8_first_of_4": collect([0xF0, 0xF3]),
        "utf8_continuation": " " + cont_strict,
        "utf8_continuation_strict": "".join(c for c in cont_strict if c not in exclude_strict),
    }


_LAZY_CACHE: Dict[str, Any] = {}


def __getattr__(name: str) -> Any:
    if name in _LAZY_CACHE:
        return _LAZY_CACHE[name]
    if name == "ENCODING_REGEXES":
        val = _build_regexes()
    elif name == "HTML_ENTITIES":
        val = _build_html_entities()
    elif name == "WIDTH_MAP":
        val = _build_width_map()
    elif name == "UTF8_CLUES":
        val = _build_utf8_clues()
    elif name == "UTF8_DETECTOR_RE":
        clues = __getattr__("UTF8_CLUES")
        val = re.compile(
            """
            (?<! [{utf8_continuation_strict}])
            (
                [{utf8_first_of_2}] [{utf8_continuation}]
                |
                [{utf8_first_of_3}] [{utf8_continuation}]{{2}}
                |
                [{utf8_first_of_4}] [{utf8_continuation}]{{3}}
            )+
            """.format(**clues),
            re.VERBOSE,
        )
    else:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    _LAZY_CACHE[name] = val
    return val


def possible_encoding(text: str, encoding: str) -> bool:
    """Return True if `text` can be encoded in `encoding` (or `'ascii'`)."""
    return _core.possible_encoding(text, encoding)
