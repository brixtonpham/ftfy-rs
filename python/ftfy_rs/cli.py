"""Command-line utility for fixing text in files or stdin (`ftfy-rs`)."""

from __future__ import annotations

import os
import sys
from typing import Optional, Sequence, Union

from ftfy_rs import TextFixerConfig, __version__, fix_file

ENCODE_ERROR_TEXT_UNIX = """ftfy error:
Unfortunately, this output stream does not support Unicode.

Your system locale may be very old or misconfigured. You should use a locale
that supports UTF-8. One way to do this is to `export LANG=C.UTF-8`.
"""

ENCODE_ERROR_TEXT_WINDOWS = """ftfy error:
Unfortunately, this output stream does not support Unicode.

You might be trying to output to the Windows Command Prompt (cmd.exe), which
does not fully support Unicode for historical reasons. In general, we recommend
finding a way to run Python without using cmd.exe.

You can work around this problem by using the '-o filename' option in ftfy to
output to a file instead.
"""

DECODE_ERROR_TEXT = """ftfy error:
This input couldn't be decoded as %r. We got the following error:

    %s

ftfy works best when its input is in a known encoding. You can use `ftfy -g`
to guess, if you're desperate. Otherwise, give the encoding name with the
`-e` option, such as `ftfy -e latin-1`.
"""

SAME_FILE_ERROR_TEXT = """ftfy error:
Can't read and write the same file. Please output to a new file instead.
"""


def main(argv: Optional[Sequence[str]] = None) -> None:
    """Run ftfy-rs as a command-line utility."""
    import argparse

    parser = argparse.ArgumentParser(
        description=f"ftfy (fixes text for you), version {__version__}"
    )
    parser.add_argument(
        "filename",
        default="-",
        nargs="?",
        help="The file whose Unicode is to be fixed. Defaults to -, meaning standard input.",
    )
    parser.add_argument(
        "-o",
        "--output",
        type=str,
        default="-",
        help="The file to output to. Defaults to -, meaning standard output.",
    )
    parser.add_argument(
        "-g",
        "--guess",
        action="store_true",
        help="Ask ftfy to guess the encoding of your input. This is risky. Overrides -e.",
    )
    parser.add_argument(
        "-e",
        "--encoding",
        type=str,
        default="utf-8",
        help="The encoding of the input. Defaults to UTF-8.",
    )
    parser.add_argument(
        "-n",
        "--normalization",
        type=str,
        default="NFC",
        help='The normalization of Unicode to apply. Defaults to NFC. Can be "none".',
    )
    parser.add_argument(
        "--preserve-entities",
        action="store_true",
        help="Leave HTML entities as they are. The default "
        "is to decode them, as long as no HTML tags have appeared in the file.",
    )

    args = parser.parse_args(argv)

    encoding: Optional[str] = args.encoding
    if args.guess:
        encoding = None

    close_in = False
    if args.filename == "-":
        infile = sys.stdin.buffer
    else:
        infile = open(args.filename, "rb")
        close_in = True

    close_out = False
    if args.output == "-":
        outfile = sys.stdout
    else:
        if os.path.realpath(args.output) == os.path.realpath(args.filename):
            if close_in:
                infile.close()
            sys.stderr.write(SAME_FILE_ERROR_TEXT)
            sys.exit(1)
        outfile = open(args.output, "w", encoding="utf-8")
        close_out = True

    normalization: Optional[str] = args.normalization
    if normalization is not None and normalization.lower() == "none":
        normalization = None

    unescape_html: Union[str, bool] = False if args.preserve_entities else "auto"
    config = TextFixerConfig(
        unescape_html=unescape_html,
        normalization=normalization,  # type: ignore[arg-type]
    )

    try:
        for line in fix_file(infile, encoding=encoding, config=config):
            try:
                outfile.write(line)
            except UnicodeEncodeError:
                if sys.platform == "win32":
                    sys.stderr.write(ENCODE_ERROR_TEXT_WINDOWS)
                else:
                    sys.stderr.write(ENCODE_ERROR_TEXT_UNIX)
                sys.exit(1)
    except UnicodeDecodeError as err:
        sys.stderr.write(DECODE_ERROR_TEXT % (encoding, err))
        sys.exit(1)
    finally:
        if close_in:
            infile.close()
        if close_out:
            outfile.close()


if __name__ == "__main__":
    main()
