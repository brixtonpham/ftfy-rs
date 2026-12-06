"""Drop-in API compatibility tests for `ftfy_rs` (matching `ftfy` v6.3.1)."""

from __future__ import annotations

import io
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

import ftfy_rs as ftfy
from ftfy_rs import (
    BYTES_ERROR_TEXT,
    FIXERS,
    ExplainedText,
    ExplanationStep,
    TextFixerConfig,
    apply_plan,
    bad_codecs,
    badness,
    chardata,
    explain_unicode,
    fix_and_explain,
    fix_encoding,
    fix_encoding_and_explain,
    fix_file,
    fix_text,
    fix_text_batch,
    fix_text_segment,
    fixes,
    formatting,
    guess_bytes,
    is_bad,
)


def test_public_api_symbols() -> None:
    assert ftfy.ftfy is ftfy.fix_text
    assert ftfy.is_bad is badness.is_bad
    assert ftfy.display_ljust is formatting.display_ljust
    assert isinstance(BYTES_ERROR_TEXT, str)
    assert "unescape_html" in FIXERS
    assert "restore_byte_a0" in FIXERS
    assert "decode_inconsistent_utf8" in FIXERS


@pytest.mark.parametrize(
    "raw,expected",
    [
        ("âœ” No problems", "✔ No problems"),
        ("&macr;\\_(ã\x83\x84)_/&macr;", "¯\\_(ツ)_/¯"),
        ("Broken text&hellip; it&#x2019;s ﬂubberiﬁc!", "Broken text… it's flubberific!"),
        ("ＬＯＵＤ　ＮＯＩＳＥＳ", "LOUD NOISES"),
        ("schÃ¶n", "schön"),
        ("voilÃ le travail", "voilà le travail"),
        ("â€œ like this â€\ufffd", '" like this \ufffd'),
        ("sÃ³", "só"),
        ("\033[36;44mblue\033[0m", "blue"),
        ("line1\r\nline2\rline3\u2028line4\u2029line5\u0085line6", "line1\nline2\nline3\nline4\nline5…line6"),
        ("\ud83d\udca9", "💩"),
        ("\udca9\ud83d", "\ufffd\ufffd"),
        ("P&EACUTE;REZ", "PÉREZ"),
        ("BUNDESSTRA&SZLIG;E", "BUNDESSTRASSE"),
        ("Clean ASCII text\nLine 2\n", "Clean ASCII text\nLine 2\n"),
    ],
    ids=[
        "checkmark",
        "shrug",
        "entities_ligatures",
        "fullwidth",
        "latin1_umlaut",
        "restore_a0",
        "lossy_quotes",
        "latin1_acute",
        "ansi_escape",
        "line_breaks",
        "surrogate_pair",
        "lone_surrogates",
        "upper_entity",
        "upper_szlig",
        "clean_ascii",
    ],
)
def test_fix_text_core_cases(raw: str, expected: str) -> None:
    assert fix_text(raw) == expected


def test_bytes_input_rejected() -> None:
    with pytest.raises(UnicodeError):
        fix_text(b"hello")  # type: ignore[arg-type]
    with pytest.raises(UnicodeError):
        fix_and_explain(b"hello")  # type: ignore[arg-type]
    with pytest.raises(UnicodeError):
        fix_encoding(b"hello")  # type: ignore[arg-type]
    with pytest.raises(UnicodeError):
        fix_encoding_and_explain(b"hello")  # type: ignore[arg-type]
    with pytest.raises(UnicodeError):
        fix_text_segment(b"hello")  # type: ignore[arg-type]
    with pytest.raises(UnicodeError):
        fix_text_batch([b"hello"])  # type: ignore[list-item]
    with pytest.raises(UnicodeError):
        guess_bytes("already str")  # type: ignore[arg-type]


def test_config_and_kwargs() -> None:
    assert fix_text("Broken text&hellip;", normalization="NFKC") == "Broken text..."
    assert fix_text("Broken text&hellip;", TextFixerConfig(normalization="NFKC")) == "Broken text..."
    assert fix_text("“hello”", uncurl_quotes=False) == "“hello”"
    assert fix_text("ﬁle", fix_latin_ligatures=False) == "ﬁle"
    assert fix_text("ＬＯＵＤ", fix_character_width=False) == "ＬＯＵＤ"
    assert fix_text("&amp;\n<html>\n&amp;") == "&\n<html>\n&amp;"
    assert fix_text_segment("&amp;\n<html>\n&amp;") == "&amp;\n<html>\n&amp;"
    assert fix_text("&amp;\n<html>\n&amp;", unescape_html=True) == "&\n<html>\n&"
    assert fix_text("&amp;\n<html>\n&amp;", unescape_html=False) == "&amp;\n<html>\n&amp;"
    with pytest.deprecated_call():
        assert fix_text("&amp;", fix_entities=False) == "&amp;"


def test_explain_and_apply_plan() -> None:
    res = fix_and_explain("schÃ¶n")
    assert isinstance(res, ExplainedText)
    assert res.text == "schön"
    assert res.explanation == [
        ExplanationStep("encode", "latin-1"),
        ExplanationStep("decode", "utf-8"),
    ]
    assert repr(res.explanation[0]) == "('encode', 'latin-1')"
    assert apply_plan("schÃ¶n", res.explanation) == "schön"

    res_no_exp = fix_and_explain("schÃ¶n", explain=False)
    assert res_no_exp.text == "schön"
    assert res_no_exp.explanation is None

    res_a0 = fix_encoding_and_explain("voilÃ le travail")
    assert res_a0.text == "voilà le travail"
    assert res_a0.explanation == [
        ("encode", "latin-1"),
        ("transcode", "restore_byte_a0"),
        ("decode", "utf-8"),
    ]
    assert apply_plan("voilÃ le travail", res_a0.explanation) == "voilà le travail"

    res_norm = fix_and_explain("e\u0301")
    assert res_norm.text == "é"
    assert res_norm.explanation == [("normalize", "NFC")]
    assert apply_plan("e\u0301", res_norm.explanation) == "é"

    with pytest.raises(ValueError):
        apply_plan("abc", [("bogus", "x")])
    with pytest.raises(ValueError):
        apply_plan("abc", [("apply", "nonexistent_fixer")])


def test_fix_text_batch_and_multithreaded() -> None:
    docs = [
        "âœ” No problems",
        "Clean ASCII document.",
        "P&EACUTE;REZ &mdash; 100&euro;",
        "ＬＯＵＤ　ＮＯＩＳＥＳ",
        "voilÃ le travail",
    ] * 40
    expected = [fix_text(d) for d in docs]
    assert fix_text_batch(docs) == expected
    assert fix_text_batch(docs, normalization="NFKC") == [
        fix_text(d, normalization="NFKC") for d in docs
    ]

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(fix_text_batch, [docs] * 4))
    assert all(r == expected for r in results)


def test_fix_text_batch_surrogates() -> None:
    # Single paired surrogate
    assert fix_text_batch(["Hello \ud83d\ude00 world"]) == ["Hello 😀 world"]
    # Lone high and low surrogates
    assert fix_text_batch(["\ud800", "\udfff", "a\ud800b\udfffc"]) == [
        "\ufffd",
        "\ufffd",
        "a\ufffdb\ufffdc",
    ]
    # Mixed batch: clean + paired surrogate + lone surrogate + empty + mojibake
    mixed = [
        "",
        "Clean ASCII document.",
        "Hello \ud83d\ude00 world",
        "Lone high \ud800 here",
        "Lone low \udfff here",
        "âœ” No problems",
        "âœ” \ud83d\ude00 &mdash; \ud800",
        "ＬＯＵＤ　ＮＯＩＳＥＳ",
        "voilÃ le travail",
        "\ud83d\udca9\udca9",
    ]
    assert fix_text_batch(mixed) == [fix_text(s) for s in mixed]

    # Large batch (>= 256) exercising Rust multi-threaded worker pool with surrogates
    large_mixed = mixed * 30
    assert fix_text_batch(large_mixed) == [fix_text(s) for s in large_mixed]

    # Config forwarding: fix_surrogates=False preserves surrogate strings verbatim
    assert fix_text_batch(mixed, fix_surrogates=False) == [
        fix_text(s, fix_surrogates=False) for s in mixed
    ]
    # Config forwarding: TextFixerConfig and kwargs
    cfg = TextFixerConfig(normalization="NFKC", unescape_html=False)
    assert fix_text_batch(mixed, config=cfg) == [fix_text(s, config=cfg) for s in mixed]
    assert fix_text_batch(mixed, normalization="NFKC", fix_surrogates=False) == [
        fix_text(s, normalization="NFKC", fix_surrogates=False) for s in mixed
    ]


def test_badness_module() -> None:
    assert is_bad("âœ”") is True
    assert is_bad("hello world") is False
    assert is_bad("café résumé") is False
    assert badness.badness("âœ” âœ”") >= 2
    assert badness.badness("clean text") == 0
    assert "c1" in badness.MOJIBAKE_CATEGORIES
    assert badness.BADNESS_RE.search("âœ”") is not None
    with pytest.warns(UserWarning):
        assert badness.sequence_weirdness("âœ”") == badness.badness("âœ”")


def test_chardata_module() -> None:
    assert chardata.possible_encoding("hello", "ascii") is True
    assert chardata.possible_encoding("café", "ascii") is False
    assert chardata.possible_encoding("café", "latin-1") is True
    assert chardata.possible_encoding("€", "sloppy-windows-1252") is True
    assert chardata.possible_encoding("\x1a", "sloppy-windows-1252") is False
    assert chardata.possible_encoding("\ufffd", "sloppy-windows-1252") is True
    assert "latin-1" in chardata.CHARMAP_ENCODINGS
    assert chardata.HTML_ENTITIES["&EACUTE;"] == "É"
    assert chardata.WIDTH_MAP[0x3000] == " "
    assert chardata.LIGATURES[ord("ﬁ")] == "fi"
    assert 0xFEFF in chardata.CONTROL_CHARS
    assert "ascii" in chardata.ENCODING_REGEXES
    assert "utf8_first_of_2" in chardata.UTF8_CLUES
    assert chardata.UTF8_DETECTOR_RE.search("Ã³") is not None


def test_fixes_module() -> None:
    assert fixes.unescape_html("&lt;tag&gt; &ntilde; &NTILDE; &#59; &#xffff; &#xffffffff;") == (
        "<tag> ñ Ñ &#59;  \ufffd"
    )
    assert fixes.remove_terminal_escapes("\033[36;44mhi\033[0m") == "hi"
    assert fixes.uncurl_quotes("\u201chere\u2019s\u201d") == '"here\'s"'
    assert fixes.fix_latin_ligatures("ﬂuﬃeﬆ") == "fluffiest"
    assert fixes.fix_character_width("Ｕﾀｰﾝ") == "Uターン"
    assert fixes.fix_line_breaks("a\r\nb\rc\u2028d\u2029e\u0085f") == "a\nb\nc\nd\ne\nf"
    assert fixes.fix_surrogates("\ud83d\udca9\udca9") == "💩\ufffd"
    assert fixes.remove_control_chars("\ufeffa\x00\x7fb\ufffcc\r\n") == "abc\r\n"
    assert fixes.remove_bom("\ufeff\ufeffhello") == "hello"
    assert fixes.decode_escapes(r"\u20a1 is colón \x41 \n") == "₡ is colón A \n"
    assert fixes.restore_byte_a0(b"voil\xc3 le") == b"voil\xc3\xa0 le"
    assert fixes.replace_lossy_sequences(b"\xe2\x80\x1a") == "\ufffd".encode("utf-8")
    assert fixes.decode_inconsistent_utf8("ok âœ” ok") == "ok ✔ ok"
    assert fixes.fix_c1_controls("\x80\x93\x94") == "€“”"

    with pytest.deprecated_call():
        assert fixes.fix_encoding("Ã³") == "ó"
    with pytest.deprecated_call():
        assert fixes.fix_encoding_and_explain("Ã³").text == "ó"
    with pytest.deprecated_call():
        assert fixes.apply_plan("Ã³", [("encode", "latin-1"), ("decode", "utf-8")]) == "ó"


def test_bad_codecs_and_guess_bytes() -> None:
    bad_codecs.ok()
    assert b"\xed\xa0\xbd\xed\xb8\x8d".decode("utf-8-variants") == "😍"
    assert b"null\xc0\x80sep".decode("cesu8") == "null\x00sep"
    assert b"\x80\x81\x82".decode("sloppy-windows-1252") == "€\x81‚"

    text, enc = guess_bytes("Renée\nFleming".encode("utf-8"))
    assert (text, enc) == ("Renée\nFleming", "utf-8")
    text2, enc2 = guess_bytes("Renée\rFleming".encode("macroman"))
    assert (text2, enc2) == ("Renée\rFleming", "macroman")
    text3, enc3 = guess_bytes(b"null\xc0\x80sep")
    assert (text3, enc3) == ("null\x00sep", "utf-8-variants")


def test_formatting_and_explain_unicode(capsys: pytest.CaptureFixture[str]) -> None:
    assert formatting.character_width("車") == 2
    assert formatting.character_width("A") == 1
    assert formatting.character_width("\u200d") == 0
    assert formatting.character_width("\n") == -1
    assert formatting.monospaced_width("ちゃぶ台返し") == 12
    assert formatting.monospaced_width("owl\u00adflavored") == 11
    assert formatting.monospaced_width("example\x80") == -1
    assert formatting.monospaced_width("\u110b\u1175\u11b8\u1102\u1175\u1103\u1161") == 6
    assert formatting.monospaced_width("\x1b[34mblue\x1b[m") == 4
    assert formatting.display_ljust("Table flip", 14, "▒") == "Table flip▒▒▒▒"
    assert formatting.display_rjust("Table flip", 14, "▒") == "▒▒▒▒Table flip"
    assert formatting.display_center("Table flip", 14, "▒") == "▒▒Table flip▒▒"

    with pytest.raises(ValueError):
        formatting.display_ljust("abc", 10, "車")

    explain_unicode("A\x00")
    out = capsys.readouterr().out
    assert "U+0041" in out
    assert "LATIN CAPITAL LETTER A" in out
    assert "U+0000" in out


def test_fix_file() -> None:
    text_stream = io.StringIO("&amp;\n<html>\n&amp;\n")
    assert list(fix_file(text_stream)) == ["&\n", "<html>\n", "&amp;\n"]

    bin_stream = io.BytesIO("schÃ¶n\n".encode("utf-8"))
    assert list(fix_file(bin_stream, encoding="utf-8")) == ["schön\n"]

    bin_guess = io.BytesIO("schÃ¶n\n".encode("utf-8"))
    assert list(fix_file(bin_guess, encoding=None)) == ["schön\n"]


def test_cli_entrypoint(tmp_path: Path) -> None:
    src = tmp_path / "in.txt"
    dst = tmp_path / "out.txt"
    src.write_bytes("âœ” No problems &amp; test\n".encode("utf-8"))
    utf8_env = {**os.environ, "PYTHONUTF8": "1", "PYTHONIOENCODING": "utf-8"}

    res = subprocess.run(
        [sys.executable, "-m", "ftfy_rs", str(src)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        env=utf8_env,
        check=True,
    )
    assert res.stdout == "✔ No problems & test\n"

    res_preserve = subprocess.run(
        [sys.executable, "-m", "ftfy_rs", "--preserve-entities", str(src)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        env=utf8_env,
        check=True,
    )
    assert res_preserve.stdout == "✔ No problems &amp; test\n"

    subprocess.run(
        [sys.executable, "-m", "ftfy_rs", str(src), "-o", str(dst)],
        env=utf8_env,
        check=True,
    )
    assert dst.read_text(encoding="utf-8") == "✔ No problems & test\n"

    # Same file error
    same = subprocess.run(
        [sys.executable, "-m", "ftfy_rs", str(src), "-o", str(src)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        env=utf8_env,
    )
    assert same.returncode == 1
    assert "Can't read and write the same file" in same.stderr

    # Stdin pipe
    stdin_res = subprocess.run(
        [sys.executable, "-m", "ftfy_rs"],
        input="schÃ¶n\n".encode("utf-8"),
        capture_output=True,
        env=utf8_env,
        check=True,
    )
    assert stdin_res.stdout.decode("utf-8").replace("\r\n", "\n") == "schön\n"
    assert os.path.exists(dst)
