"""Differential parity tests comparing `ftfy_rs` against upstream `ftfy`."""

from __future__ import annotations

import random
import unicodedata

import pytest

py_ftfy = pytest.importorskip("ftfy")

import ftfy_rs as rs_ftfy  # noqa: E402
from ftfy_rs import _core  # noqa: E402


PARITY_SAMPLES = [
    ("ascii_clean", "Just plain ASCII text.\nLine two.\n"),
    ("utf8_clean", "Café résumé naïve façade — 日本語 한국어 العربية Привет Ελληνικά 🚀\n"),
    ("win1252_classic", "âœ” No problems — â€œhelloâ€ â€™worldâ€™"),
    ("double_utf8", "CafÃƒÂ© rÃƒÂ©sumÃƒÂ© naÃƒÂ¯ve faÃƒÂ§ade"),
    ("triple_utf8", "CafÃƒÂƒÃ‚Â©"),
    ("macroman_mojibake", "‚Äúquoted‚Äù ‚Äî √©"),
    ("win1251_mojibake", "РџСЂРёРІРµС‚ РјРёСЂ"),
    ("win1250_mojibake", "Å¾luÅ¥ouÄŤkÃ½ kÅ¯Åˆ"),
    ("restore_a0_fr", "voilÃ le travail Ã la mode"),
    ("restore_a0_pt", "Ã s vezes Ã quele Ã quela Ã quilo"),
    ("lossy_quotes", "â€œ like this â€\ufffd and â€\ufffdmore"),
    ("inconsistent_mixed", "Clean café then âœ” mojibake then 日本語"),
    ("html_entities", "P&EACUTE;REZ &mdash; 100&euro; &ntilde; &NTILDE; &#x2019; &#59; &#xffff; &#xffffffff;"),
    ("html_auto_tag", "&amp;\n<div>&amp;</div>\n&amp;"),
    ("ansi_and_ctrl", "\x01\x1b[36;44mcolored\x1b[0m\ufeff\x7f\u206a\ufffc"),
    ("ligatures_width", "ﬂuﬃeﬆ ＬＯＵＤ　ＮＯＩＳＥＳ Ｕﾀｰﾝ Ĳssel"),
    ("line_breaks", "a\r\nb\rc\u2028d\u2029e\u0085f"),
    ("surrogates", "emoji \ud83d\udca9 lone \udca9\ud83d end"),
    ("combining_nfd", "Cafe\u0301 re\u0301sume\u0301 \u1100\u1161\u11a8"),
    ("c1_controls", "price \x8010 \x93quoted\x94 \x85"),
    ("bom_mojibake", "ï»¿hello world"),
    ("ohio_flag", "#ohio 🏴\U000e0075\U000e0073\U000e006f\U000e0068\U000e007f 🇺🇸"),
]


@pytest.mark.parametrize(
    "text",
    [s for _, s in PARITY_SAMPLES],
    ids=[name for name, _ in PARITY_SAMPLES],
)
def test_fix_text_and_explain_parity(text: str) -> None:
    assert rs_ftfy.fix_text(text) == py_ftfy.fix_text(text)
    assert rs_ftfy.fix_text(text, normalization="NFKC") == py_ftfy.fix_text(
        text, normalization="NFKC"
    )
    assert rs_ftfy.fix_text(text, normalization=None) == py_ftfy.fix_text(
        text, normalization=None
    )
    assert rs_ftfy.fix_text_segment(text) == py_ftfy.fix_text_segment(text)

    if "\ud83d" not in text:
        assert rs_ftfy.fix_and_explain(text) == py_ftfy.fix_and_explain(text)
        assert rs_ftfy.fix_encoding(text) == py_ftfy.fix_encoding(text)
        assert rs_ftfy.fix_encoding_and_explain(text) == py_ftfy.fix_encoding_and_explain(text)
        assert rs_ftfy.badness.is_bad(text) == py_ftfy.badness.is_bad(text)
        assert rs_ftfy.badness.badness(text) == py_ftfy.badness.badness(text)


def test_multilayer_encoding_parity() -> None:
    base = "Café résumé — “hello” ✔ 日本語 Привет"
    for enc in (
        "latin-1",
        "sloppy-windows-1252",
        "sloppy-windows-1251",
        "sloppy-windows-1250",
        "macroman",
        "cp437",
    ):
        layer1 = base.encode("utf-8").decode(enc)
        layer2 = layer1.encode("utf-8").decode("latin-1")
        layer3 = layer2.encode("utf-8").decode("sloppy-windows-1252")
        for sample in (layer1, layer2, layer3):
            assert rs_ftfy.fix_text(sample) == py_ftfy.fix_text(sample)
            assert rs_ftfy.fix_encoding_and_explain(sample) == py_ftfy.fix_encoding_and_explain(
                sample
            )


def test_batch_parity() -> None:
    docs = [s for _, s in PARITY_SAMPLES] + [
        "",
        "Hello \ud83d\ude00 world",
        "\ud800",
        "\udfff",
        "âœ” \ud83d\ude00 \ud800",
    ]
    assert rs_ftfy.fix_text_batch(docs) == [py_ftfy.fix_text(d) for d in docs]
    assert rs_ftfy.fix_text_batch(docs, fix_surrogates=False) == [
        rs_ftfy.fix_text(d, fix_surrogates=False) for d in docs
    ]


def test_unicode_normalization_parity_sample() -> None:
    rng = random.Random(2026)
    pool = (
        [chr(c) for c in range(0x00C0, 0x0180)]
        + [chr(c) for c in range(0x0300, 0x0350)]
        + [chr(c) for c in range(0x1100, 0x11C3)]
        + ["\u09c7", "\u09be", "\u09d7", "\u212b", "\ufb01", "\u2026", "é", "가"]
    )
    for _ in range(500):
        s = "".join(rng.choices(pool, k=rng.randint(1, 10)))
        for form in ("NFC", "NFD", "NFKC", "NFKD"):
            assert _core.normalize_unicode(s, form) == unicodedata.normalize(form, s)


def test_badness_and_byte_transcoders_fuzz_parity() -> None:
    rng = random.Random(99)
    cpool = list(set("".join(py_ftfy.badness.MOJIBAKE_CATEGORIES.values())))
    cpool += list("abcABC .?!,-0123\n\tÂÃÎÐ×ØÙà√≈‚ÄвЂВГРСГўβ€ΒΓΞΟāŒœ°")
    for _ in range(500):
        s = "".join(rng.choices(cpool, k=rng.randint(1, 25)))
        assert rs_ftfy.badness.badness(s) == py_ftfy.badness.badness(s)
        assert rs_ftfy.badness.is_bad(s) == py_ftfy.badness.is_bad(s)

    bpool = [0x20, 0x1A, ord("?"), 0xC2, 0xC3, 0xE2, 0xED, 0xF0, 0x80, 0xA0, 0xB0, ord("s")]
    for _ in range(500):
        b = bytes(rng.choices(bpool, k=rng.randint(1, 20)))
        assert rs_ftfy.fixes.restore_byte_a0(b) == py_ftfy.fixes.restore_byte_a0(b)
        assert rs_ftfy.fixes.replace_lossy_sequences(b) == py_ftfy.fixes.replace_lossy_sequences(b)
