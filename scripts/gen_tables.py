#!/usr/bin/env python3
"""Generate compact static Rust tables (src/tables.rs) from Python stdlib & ftfy 6.3.1 data.

Run via: .venv/bin/python scripts/gen_tables.py
"""

from __future__ import annotations

import html
import html.entities
import unicodedata
from pathlib import Path
from typing import Dict, List, Tuple

import ftfy.bad_codecs
import ftfy.chardata
import wcwidth as _wcwidth

ftfy.bad_codecs.ok()

OUT_PATH = Path(__file__).resolve().parent.parent / "src" / "tables.rs"


def rust_char(ch: str) -> str:
    cp = ord(ch)
    if cp == ord("\\"):
        return "'\\\\'"
    if cp == ord("'"):
        return "'\\''"
    if 0x20 <= cp <= 0x7E:
        return f"'{ch}'"
    return f"'\\u{{{cp:04X}}}'"


def rust_str(s: str) -> str:
    out = ['"']
    for ch in s:
        cp = ord(ch)
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif 0x20 <= cp <= 0x7E:
            out.append(ch)
        else:
            out.append(f"\\u{{{cp:04X}}}")
    out.append('"')
    return "".join(out)


def build_charmap_tables() -> List[Tuple[str, List[str], List[Tuple[int, int]], bool]]:
    """Return (const_name, decode_256, encode_non_ascii_sorted, is_sloppy)."""
    specs = [
        ("SLOPPY_WINDOWS_1252", "sloppy-windows-1252", True),
        ("SLOPPY_WINDOWS_1251", "sloppy-windows-1251", True),
        ("SLOPPY_WINDOWS_1250", "sloppy-windows-1250", True),
        ("SLOPPY_WINDOWS_1253", "sloppy-windows-1253", True),
        ("SLOPPY_WINDOWS_1254", "sloppy-windows-1254", True),
        ("SLOPPY_WINDOWS_1257", "sloppy-windows-1257", True),
        ("ISO_8859_2", "iso-8859-2", False),
        ("MACROMAN", "macroman", False),
        ("CP437", "cp437", False),
    ]
    out = []
    for const_name, enc_name, is_sloppy in specs:
        dec: List[str] = []
        enc_map: Dict[int, int] = {}
        for b in range(256):
            ch = bytes([b]).decode(enc_name)
            dec.append(ch)
            cp = ord(ch)
            if b >= 0x80 or b == 0x1A:
                if b == 0x1A and not is_sloppy:
                    continue
                enc_map[cp] = b
        enc_sorted = sorted(enc_map.items())
        out.append((const_name, dec, enc_sorted, is_sloppy))
    return out


def build_html_entities() -> List[Tuple[str, str]]:
    entities: Dict[str, str] = {}
    for name, char in html.entities.html5.items():
        if name.endswith(";"):
            key = name[:-1]
            entities[key] = char
            if name == name.lower():
                name_upper = name.upper()
                entity_upper = "&" + name_upper
                if html.unescape(entity_upper) == entity_upper:
                    entities[name_upper[:-1]] = char.upper()
    return sorted(entities.items(), key=lambda kv: kv[0])


def build_width_map() -> List[Tuple[int, str]]:
    items: List[Tuple[int, str]] = [(0x3000, " ")]
    for i in range(0xFF01, 0xFFF0):
        ch = chr(i)
        alt = unicodedata.normalize("NFKC", ch)
        if alt != ch:
            items.append((i, alt))
    items.sort()
    return items


def build_unicode_norm_tables() -> Tuple[
    List[Tuple[int, int]],
    List[Tuple[int, str]],
    List[Tuple[int, str]],
    List[Tuple[int, int, int]],
    List[int],
    List[int],
]:
    """Build exact UAX #15 tables from Python's unicodedata."""
    ccc_list: List[Tuple[int, int]] = []
    canon_decomp: Dict[int, str] = {}
    compat_decomp: Dict[int, str] = {}
    canon_comp: Dict[Tuple[int, int], int] = {}

    for cp in range(0x110000):
        if 0xD800 <= cp <= 0xDFFF:
            continue
        ch = chr(cp)
        ccc = unicodedata.combining(ch)
        if ccc != 0:
            ccc_list.append((cp, ccc))

        # Skip algorithmic Hangul syllables U+AC00..U+D7A3
        if 0xAC00 <= cp <= 0xD7A3:
            continue

        raw_decomp = unicodedata.decomposition(ch)
        if not raw_decomp:
            continue
        parts = raw_decomp.split()
        is_compat = parts[0].startswith("<")
        hex_parts = parts[1:] if is_compat else parts
        mapped = "".join(chr(int(h, 16)) for h in hex_parts)

        if is_compat:
            compat_decomp[cp] = mapped
        else:
            canon_decomp[cp] = mapped
            if len(mapped) == 2:
                a, b = ord(mapped[0]), ord(mapped[1])
                if unicodedata.combining(mapped[0]) == 0:
                    # Check composition exclusion via Python's NFC
                    if unicodedata.normalize("NFC", mapped) == ch:
                        canon_comp[(a, b)] = cp

    # Sanity-check full recursive decomposition + composition
    canon_comp_list = sorted((a, b, c) for (a, b), c in canon_comp.items())
    nfc_no = sorted(
        cp
        for cp in range(0x110000)
        if not (0xD800 <= cp <= 0xDFFF) and unicodedata.normalize("NFC", chr(cp)) != chr(cp)
    )
    ccc0_comp_seconds = sorted(
        {b for (_a, b, _c) in canon_comp_list if unicodedata.combining(chr(b)) == 0}
    )
    return (
        ccc_list,
        sorted(canon_decomp.items()),
        sorted(compat_decomp.items()),
        canon_comp_list,
        nfc_no,
        ccc0_comp_seconds,
    )


def build_wcwidth_ranges() -> Tuple[List[Tuple[int, int]], List[Tuple[int, int]]]:
    """Build compact (start, end) inclusive ranges for width 0 and width 2."""
    zero_cps: List[int] = []
    wide_cps: List[int] = []
    for cp in range(0x110000):
        if 0xD800 <= cp <= 0xDFFF:
            continue
        # Match ftfy 6.3.1 formatting.py doctest: SOFT HYPHEN U+00AD has width 0
        if cp == 0x00AD:
            zero_cps.append(cp)
            continue
        w = _wcwidth.wcwidth(chr(cp))
        if w == 0:
            zero_cps.append(cp)
        elif w == 2:
            wide_cps.append(cp)

    def compress(cps: List[int]) -> List[Tuple[int, int]]:
        if not cps:
            return []
        ranges: List[Tuple[int, int]] = []
        start = prev = cps[0]
        for cp in cps[1:]:
            if cp == prev + 1:
                prev = cp
            else:
                ranges.append((start, prev))
                start = prev = cp
        ranges.append((start, prev))
        return ranges

    return compress(zero_cps), compress(wide_cps)


def expand_regex_class(spec: str) -> List[int]:
    """Expand a Python regex character-class body (supporting a-z ranges)."""
    out = set()
    i = 0
    n = len(spec)
    while i < n:
        if i + 2 < n and spec[i + 1] == "-":
            for cp in range(ord(spec[i]), ord(spec[i + 2]) + 1):
                out.add(cp)
            i += 3
        else:
            out.add(ord(spec[i]))
            i += 1
    return sorted(out)


def main() -> None:
    lines: List[str] = [
        "// @generated by scripts/gen_tables.py — do not edit by hand.",
        "",
    ]

    # 1. Charmap tables
    charmaps = build_charmap_tables()
    for const_name, dec, enc_sorted, _is_sloppy in charmaps:
        lines.append(f"pub const {const_name}_DECODE: [char; 256] = [")
        for row_start in range(0, 256, 8):
            row = ", ".join(rust_char(c) for c in dec[row_start : row_start + 8])
            lines.append(f"    {row},")
        lines.append("];")
        lines.append("")
        lines.append(f"pub const {const_name}_ENCODE: &[(u32, u8)] = &[")
        for row_start in range(0, len(enc_sorted), 6):
            row = ", ".join(
                f"(0x{cp:04X}, 0x{b:02X})"
                for cp, b in enc_sorted[row_start : row_start + 6]
            )
            lines.append(f"    {row},")
        lines.append("];")
        lines.append("")

    # 2. HTML entities (sorted by key without & and ;)
    html_ents = build_html_entities()
    lines.append(f"// {len(html_ents)} semicolon-terminated HTML5 + uppercase entities")
    lines.append("pub const HTML_ENTITIES: &[(&str, &str)] = &[")
    for k, v in html_ents:
        lines.append(f"    ({rust_str(k)}, {rust_str(v)}),")
    lines.append("];")
    lines.append("")

    # 3. WIDTH_MAP
    width_map = build_width_map()
    lines.append(f"// {len(width_map)} fullwidth/halfwidth character mappings")
    lines.append("pub const WIDTH_MAP: &[(u32, &str)] = &[")
    for cp, repl in width_map:
        lines.append(f"    (0x{cp:04X}, {rust_str(repl)}),")
    lines.append("];")
    lines.append("")

    # 4. UTF8_CLUES sorted arrays
    for key in [
        "utf8_first_of_2",
        "utf8_first_of_3",
        "utf8_first_of_4",
        "utf8_continuation",
        "utf8_continuation_strict",
    ]:
        cps = expand_regex_class(ftfy.chardata.UTF8_CLUES[key])
        const_name = key.upper()
        lines.append(f"pub const {const_name}: &[u32] = &[")
        for row_start in range(0, len(cps), 8):
            row = ", ".join(f"0x{cp:04X}" for cp in cps[row_start : row_start + 8])
            lines.append(f"    {row},")
        lines.append("];")
        lines.append("")

    # 5. Unicode Normalization tables
    (
        ccc_list,
        canon_decomp,
        compat_decomp,
        canon_comp_list,
        nfc_no,
        ccc0_comp_seconds,
    ) = build_unicode_norm_tables()
    lines.append(f"// {len(ccc_list)} non-zero Canonical Combining Class entries")
    lines.append("pub const UNICODE_CCC: &[(u32, u8)] = &[")
    for row_start in range(0, len(ccc_list), 6):
        row = ", ".join(
            f"(0x{cp:04X}, {ccc})" for cp, ccc in ccc_list[row_start : row_start + 6]
        )
        lines.append(f"    {row},")
    lines.append("];")
    lines.append("")

    lines.append(f"// {len(nfc_no)} codepoints where NFC(c) != c (singletons / exclusions)")
    lines.append("pub const UNICODE_NFC_NO: &[u32] = &[")
    for row_start in range(0, len(nfc_no), 8):
        row = ", ".join(f"0x{cp:04X}" for cp in nfc_no[row_start : row_start + 8])
        lines.append(f"    {row},")
    lines.append("];")
    lines.append("")

    lines.append(f"// {len(ccc0_comp_seconds)} CCC==0 codepoints that can compose as second char")
    lines.append("pub const UNICODE_CCC0_COMP_SECONDS: &[u32] = &[")
    for row_start in range(0, len(ccc0_comp_seconds), 8):
        row = ", ".join(f"0x{cp:04X}" for cp in ccc0_comp_seconds[row_start : row_start + 8])
        lines.append(f"    {row},")
    lines.append("];")
    lines.append("")

    lines.append(f"// {len(canon_decomp)} canonical decompositions (excluding Hangul)")
    lines.append("pub const UNICODE_CANON_DECOMP: &[(u32, &str)] = &[")
    for cp, mapped in canon_decomp:
        lines.append(f"    (0x{cp:04X}, {rust_str(mapped)}),")
    lines.append("];")
    lines.append("")

    lines.append(f"// {len(compat_decomp)} compatibility decompositions")
    lines.append("pub const UNICODE_COMPAT_DECOMP: &[(u32, &str)] = &[")
    for cp, mapped in compat_decomp:
        lines.append(f"    (0x{cp:04X}, {rust_str(mapped)}),")
    lines.append("];")
    lines.append("")

    lines.append(f"// {len(canon_comp_list)} canonical composition pairs: ((a << 21) | b, composed)")
    lines.append("pub const UNICODE_CANON_COMP: &[(u64, u32)] = &[")
    for row_start in range(0, len(canon_comp_list), 3):
        row = ", ".join(
            f"(0x{((a << 21) | b):011X}, 0x{c:04X})"
            for a, b, c in canon_comp_list[row_start : row_start + 3]
        )
        lines.append(f"    {row},")
    lines.append("];")
    lines.append("")

    # 6. wcwidth ranges
    zero_ranges, wide_ranges = build_wcwidth_ranges()
    lines.append(f"// {len(zero_ranges)} zero-width codepoint ranges")
    lines.append("pub const WCWIDTH_ZERO_RANGES: &[(u32, u32)] = &[")
    for row_start in range(0, len(zero_ranges), 4):
        row = ", ".join(
            f"(0x{a:04X}, 0x{b:04X})" for a, b in zero_ranges[row_start : row_start + 4]
        )
        lines.append(f"    {row},")
    lines.append("];")
    lines.append("")

    lines.append(f"// {len(wide_ranges)} double-width codepoint ranges")
    lines.append("pub const WCWIDTH_WIDE_RANGES: &[(u32, u32)] = &[")
    for row_start in range(0, len(wide_ranges), 4):
        row = ", ".join(
            f"(0x{a:04X}, 0x{b:04X})" for a, b in wide_ranges[row_start : row_start + 4]
        )
        lines.append(f"    {row},")
    lines.append("];")
    lines.append("")

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {OUT_PATH} ({OUT_PATH.stat().st_size:,} bytes, {len(lines):,} lines)")


if __name__ == "__main__":
    main()
