"""Heuristic for detecting likely mojibake, backed by Rust."""

from __future__ import annotations

import re
import warnings
from typing import Any, Dict

from ftfy_rs import _core

MOJIBAKE_CATEGORIES: Dict[str, str] = {
    "common": (
        "\u00a0\u00ad\u00b7\u00b4\u2013\u2014\u2015\u2026\u2019"
    ),
    "c1": "\x80-\x9f",
    "bad": (
        "\u00a6\u00a4\u00a8\u00ac\u00af\u00b8\u0192\u02c6\u02c7\u02d8"
        "\u02db\u02dc\u2020\u2021\u2030\u2310\u25ca\ufffd\u00aa\u00ba"
    ),
    "law": "\u00b6\u00a7",
    "currency": "\u00a2\u00a3\u00a5\u20a7\u20ac",
    "start_punctuation": (
        "\u00a1\u00ab\u00bf\u00a9\u0384\u0385\u2018\u201a\u201c\u201e"
        "\u2022\u2039\uf8ff"
    ),
    "end_punctuation": "\u00ae\u00bb\u02dd\u201d\u203a\u2122",
    "numeric": (
        "\u00b2\u00b3\u00b9\u00b1\u00bc\u00bd\u00be\u00d7\u00b5\u00f7"
        "\u2044\u2202\u2206\u220f\u2211\u221a\u221e\u2229\u222b\u2248"
        "\u2260\u2261\u2264\u2265\u2116"
    ),
    "kaomoji": (
        "\u00d2-\u00d6\u00d9-\u00dc\u00f2-\u00f6\u00f8-\u00fc"
        "\u0150\u014c\u016a\u0172\u00b0"
    ),
    "upper_accented": (
        "\xc0-\xd1\u00d8\u00dc\u00dd\u0102\u0100\u0104\u0106\u010c\u010e"
        "\u0110\u0118\u011a\u0112\u0116\u011e\u0122\u0130\u012a\u0136"
        "\u0139\u013d\u0141\u013b\u0143\u0147\u0145\u0152\u0158\u015a"
        "\u015e\u0160\u0162\u0164\u016e\u0170\u0178\u0179\u017b\u017d"
        "\u0490"
    ),
    "lower_accented": (
        "\u00df\xe0-\xf1\u0103\u0105\u0101\u0107\u010d\u010f\u0111\u0119"
        "\u011b\u0113\u0117\u011f\u0123\u012f\u012b\u0137\u013a\u013e"
        "\u0142\u013c\u0153\u0155\u015b\u015f\u0161\u0165\u00fc\u017a"
        "\u017c\u017e\u0491\ufb01\ufb02"
    ),
    "upper_common": (
        "\u00de\u0391-\u03a9\u0386\u0388\u0389\u038a\u038c\u038e\u038f"
        "\u03aa\u03ab\u0401-\u042f"
    ),
    "lower_common": (
        "\u03b1-\u03c9\u03ac\u03ad\u03ae\u03af\u03b0\u0430-\u045f"
    ),
    "box": "\u2502\u250c\u2510\u2518\u251c\u2524\u252c\u253c\u2550-\u256c\u2580\u2584\u2588\u258c\u2590\u2591\u2592\u2593",
}

_BADNESS_RE_CACHE: Any = None


def _compile_badness_re() -> Any:
    global _BADNESS_RE_CACHE
    if _BADNESS_RE_CACHE is None:
        _BADNESS_RE_CACHE = re.compile(
            r"""
            [{c1}]
            |
            [{bad}{lower_accented}{upper_accented}{box}{start_punctuation}{end_punctuation}{currency}{numeric}{law}] [{bad}]
            |
            [a-zA-Z] [{lower_common}{upper_common}] [{bad}]
            |
            [{bad}] [{lower_accented}{upper_accented}{box}{start_punctuation}{end_punctuation}{currency}{numeric}{law}]
            |
            [{lower_accented}{lower_common}{box}{end_punctuation}{currency}{numeric}] [{upper_accented}]
            |
            [{box}{end_punctuation}{currency}{numeric}] [{lower_accented}]
            |
            [{lower_accented}{box}{end_punctuation}] [{currency}]
            |
            \s [{upper_accented}] [{currency}]
            |
            [{upper_accented}{box}] [{numeric}{law}]
            |
            [{lower_accented}{upper_accented}{box}{currency}{end_punctuation}] [{start_punctuation}] [{numeric}]
            |
            [{lower_accented}{upper_accented}{currency}{numeric}{box}{law}] [{end_punctuation}] [{start_punctuation}]
            |
            [{currency}{numeric}{box}] [{start_punctuation}]
            |
            [a-z] [{upper_accented}] [{start_punctuation}{currency}]
            |
            [{box}] [{kaomoji}]
            |
            [{lower_accented}{upper_accented}{currency}{numeric}{start_punctuation}{end_punctuation}{law}] [{box}]
            |
            [{box}] [{end_punctuation}]
            |
            [{lower_accented}{upper_accented}] [{start_punctuation}{end_punctuation}] \w
            |
            [Œœ][^A-Za-z]
            |
            [{upper_accented}]°
            |
            [ÂÃÎÐ][€œŠš¢£Ÿž\xa0\xad®©°·»{start_punctuation}{end_punctuation}–—´]
            |
            × [²³]
            |
              [ØÙ] [{common}{currency}{bad}{numeric}{start_punctuation}ŸŠ®°µ»]
              [ØÙ] [{common}{currency}{bad}{numeric}{start_punctuation}ŸŠ®°µ»]
            |
            à[²µ¹¼½¾]
            |
            √[±∂†≠®™´≤≥¥µø]
            |
            ≈[°¢]
            |
            ‚Ä[ìîïòôúùû†°¢π]
            |
            ‚[âó][àä°ê]
            |
            вЂ
            |
            [ВГРС][{c1}{bad}{start_punctuation}{end_punctuation}{currency}°µ][ВГРС]
            |
            ГўВЂВ.[A-Za-z ]
            |
            Ã[\xa0¡]
            |
            [a-z]\s?[ÃÂ][ ]
            |
            ^[ÃÂ][ ]
            |
            [a-z.,?!{end_punctuation}] Â [ {start_punctuation}{end_punctuation}]
            |
            β€[™\xa0Ά\xad®°]
            |
            [ΒΓΞΟ][{c1}{bad}{start_punctuation}{end_punctuation}{currency}°][ΒΓΞΟ]
            |
            ā€
            """.format(**MOJIBAKE_CATEGORIES),
            re.VERBOSE,
        )
    return _BADNESS_RE_CACHE


def __getattr__(name: str) -> Any:
    if name == "BADNESS_RE":
        return _compile_badness_re()
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def sequence_weirdness(text: str) -> int:
    """Deprecated alias for `badness()`, preserved for backward compatibility."""
    warnings.warn(
        "`sequence_weirdness()` is an old heuristic, and the current "
        "closest equivalent is `ftfy.badness.badness()`"
    )
    return badness(text)


def badness(text: str) -> int:
    """Count unlikely mojibake character sequences in `text`."""
    return _core.badness_score(text)


def is_bad(text: str) -> bool:
    """Return True iff `text` looks like it contains mojibake."""
    return _core.is_bad(text)
