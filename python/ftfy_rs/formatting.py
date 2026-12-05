"""Terminal display width and justification matching `ftfy.formatting`, backed by Rust."""

from __future__ import annotations

from ftfy_rs import _core


def character_width(char: str) -> int:
    """Return monospaced terminal cell width for a single character (0, 1, 2, or -1)."""
    return _core.character_width(char)


def monospaced_width(text: str) -> int:
    """Return monospaced terminal display width of `text`, or -1 on control chars."""
    return _core.monospaced_width(text)


def display_ljust(text: str, width: int, fillchar: str = " ") -> str:
    """Left-justify `text` to at least `width` terminal cells."""
    return _core.display_ljust(text, width, fillchar)


def display_rjust(text: str, width: int, fillchar: str = " ") -> str:
    """Right-justify `text` to at least `width` terminal cells."""
    return _core.display_rjust(text, width, fillchar)


def display_center(text: str, width: int, fillchar: str = " ") -> str:
    """Center `text` to at least `width` terminal cells."""
    return _core.display_center(text, width, fillchar)
