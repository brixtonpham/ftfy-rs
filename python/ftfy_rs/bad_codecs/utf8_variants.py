"""Codec for utf-8-variants (CESU-8 and Java modified UTF-8)."""

from __future__ import annotations

import codecs
import re
from encodings.utf_8 import (
    IncrementalDecoder as UTF8IncrementalDecoder,
)
from encodings.utf_8 import (
    IncrementalEncoder as UTF8IncrementalEncoder,
)
from typing import Callable, Optional, Tuple

NAME = "utf-8-variants"

CESU8_EXPR = (
    b"("
    b"\xed"
    b"([\xa0-\xaf]|$)"
    b"([\x80-\xbf]|$)"
    b"(\xed|$)"
    b"([\xb0-\xbf]|$)"
    b"([\x80-\xbf]|$)"
    b")"
)

CESU8_RE = re.compile(CESU8_EXPR)
SURROGATE_EXPR = b"(\xed([\xa0-\xbf]|$)([\x80-\xbf]|$))"
NULL_EXPR = b"(\xc0(\x80|$))"
SPECIAL_BYTES_RE = re.compile(b"|".join([NULL_EXPR, CESU8_EXPR, SURROGATE_EXPR]))


class IncrementalDecoder(UTF8IncrementalDecoder):
    """Incremental decoder extending Python's UTF-8 decoder with CESU-8 and Java null."""

    @staticmethod
    def _buffer_decode(  # type: ignore[override]
        input: bytes, errors: Optional[str], final: bool
    ) -> Tuple[str, int]:
        decoded_segments = []
        position = 0
        while True:
            decoded, consumed = IncrementalDecoder._buffer_decode_step(
                input[position:], errors, final
            )
            if consumed == 0:
                break
            decoded_segments.append(decoded)
            position += consumed

        if final:
            assert position == len(input)

        return "".join(decoded_segments), position

    @staticmethod
    def _buffer_decode_step(
        input: bytes, errors: Optional[str], final: bool
    ) -> Tuple[str, int]:
        sup = UTF8IncrementalDecoder._buffer_decode
        match = SPECIAL_BYTES_RE.search(input)
        if match is None:
            return sup(input, errors, final)

        cutoff = match.start()
        if cutoff > 0:
            return sup(input[:cutoff], errors, True)

        if input.startswith(b"\xc0"):
            if len(input) > 1:
                return "\u0000", 2
            if final:
                return sup(input, errors, True)
            return "", 0
        return IncrementalDecoder._buffer_decode_surrogates(sup, input, errors, final)

    @staticmethod
    def _buffer_decode_surrogates(
        sup: Callable[[bytes, Optional[str], bool], Tuple[str, int]],
        input: bytes,
        errors: Optional[str],
        final: bool,
    ) -> Tuple[str, int]:
        if len(input) < 6:
            if final:
                return sup(input, errors, final)
            return "", 0
        if CESU8_RE.match(input):
            codepoint = (
                ((input[1] & 0x0F) << 16)
                + ((input[2] & 0x3F) << 10)
                + ((input[4] & 0x0F) << 6)
                + (input[5] & 0x3F)
                + 0x10000
            )
            return chr(codepoint), 6
        return sup(input[:3], errors, False)


IncrementalEncoder = UTF8IncrementalEncoder


class StreamWriter(codecs.StreamWriter):
    @staticmethod
    def encode(input: str, errors: str = "strict") -> Tuple[bytes, int]:
        return IncrementalEncoder(errors).encode(input, final=True), len(input)


class StreamReader(codecs.StreamReader):
    @staticmethod
    def decode(input: bytes, errors: str = "strict") -> Tuple[str, int]:
        return IncrementalDecoder(errors).decode(input, final=True), len(input)


CODEC_INFO = codecs.CodecInfo(
    name=NAME,
    encode=StreamWriter.encode,
    decode=StreamReader.decode,
    incrementalencoder=IncrementalEncoder,
    incrementaldecoder=IncrementalDecoder,
    streamreader=StreamReader,
    streamwriter=StreamWriter,
)
