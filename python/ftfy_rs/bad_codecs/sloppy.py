"""Character-map encodings that map unassigned bytes to Latin-1 codepoints."""

from __future__ import annotations

import codecs
from encodings import normalize_encoding
from typing import Dict, Optional, Tuple

REPLACEMENT_CHAR = "\ufffd"


def make_sloppy_codec(encoding: str) -> codecs.CodecInfo:
    """Create a sloppy variant of a single-byte codec."""
    all_bytes = bytes(range(256))
    sloppy_chars = list(all_bytes.decode("latin-1"))
    decoded_chars = all_bytes.decode(encoding, errors="replace")

    for i, char in enumerate(decoded_chars):
        if char != REPLACEMENT_CHAR:
            sloppy_chars[i] = char

    sloppy_chars[0x1A] = REPLACEMENT_CHAR

    decoding_table = "".join(sloppy_chars)
    encoding_table = codecs.charmap_build(decoding_table)

    class Codec(codecs.Codec):
        def encode(
            self, input: str, errors: Optional[str] = "strict"
        ) -> Tuple[bytes, int]:
            return codecs.charmap_encode(input, errors or "strict", encoding_table)

        def decode(
            self, input: bytes, errors: Optional[str] = "strict"
        ) -> Tuple[str, int]:
            return codecs.charmap_decode(
                input, errors or "strict", decoding_table  # type: ignore[arg-type]
            )

    class IncrementalEncoder(codecs.IncrementalEncoder):
        def encode(self, input: str, final: bool = False) -> bytes:
            return codecs.charmap_encode(input, self.errors, encoding_table)[0]

    class IncrementalDecoder(codecs.IncrementalDecoder):
        def decode(self, input: bytes, final: bool = False) -> str:  # type: ignore[override]
            return codecs.charmap_decode(
                input, self.errors, decoding_table  # type: ignore[arg-type]
            )[0]

    class StreamWriter(Codec, codecs.StreamWriter):
        pass

    class StreamReader(Codec, codecs.StreamReader):
        pass

    return codecs.CodecInfo(
        name="sloppy-" + encoding,
        encode=Codec().encode,
        decode=Codec().decode,
        incrementalencoder=IncrementalEncoder,
        incrementaldecoder=IncrementalDecoder,
        streamreader=StreamReader,
        streamwriter=StreamWriter,
    )


CODECS: Dict[str, codecs.CodecInfo] = {}
INCOMPLETE_ENCODINGS = (
    [f"windows-{num}" for num in range(1250, 1259)]
    + [f"iso-8859-{num}" for num in (3, 6, 7, 8, 11)]
    + [f"cp{num}" for num in range(1250, 1259)]
    + ["cp874"]
)

for _encoding in INCOMPLETE_ENCODINGS:
    _new_name = normalize_encoding("sloppy-" + _encoding)
    CODECS[_new_name] = make_sloppy_codec(_encoding)
