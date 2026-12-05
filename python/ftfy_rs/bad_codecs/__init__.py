"""Codecs for decoding common flawed encodings (utf-8-variants, sloppy-*)."""

from __future__ import annotations

import codecs
from encodings import normalize_encoding
from typing import Dict, Optional

_CACHE: Dict[str, codecs.CodecInfo] = {}

UTF8_VAR_NAMES = (
    "utf_8_variants",
    "utf8_variants",
    "utf_8_variant",
    "utf8_variant",
    "utf_8_var",
    "utf8_var",
    "cesu_8",
    "cesu8",
    "java_utf_8",
    "java_utf8",
)


def search_function(encoding: str) -> Optional[codecs.CodecInfo]:
    """Register sloppy single-byte codecs and utf-8-variants with Python's codecs API."""
    if encoding in _CACHE:
        return _CACHE[encoding]

    norm_encoding = normalize_encoding(encoding)
    codec: Optional[codecs.CodecInfo] = None
    if norm_encoding in UTF8_VAR_NAMES:
        from ftfy_rs.bad_codecs.utf8_variants import CODEC_INFO

        codec = CODEC_INFO
    elif norm_encoding.startswith("sloppy_"):
        from ftfy_rs.bad_codecs.sloppy import CODECS

        codec = CODECS.get(norm_encoding)

    if codec is not None:
        _CACHE[encoding] = codec

    return codec


def ok() -> None:
    """No-op marker indicating `bad_codecs` has been imported for its side effects."""


codecs.register(search_function)
