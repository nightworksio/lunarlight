"""What Rust calls a character's classes, for the withholder to read a word
by as the crate does: white space, alphabetic, lowercase and numeric are
Unicode's properties there, as the crate ``lunarlight-unicode`` has them.

The tables are that crate's, at its one version of Unicode, in ``_tables``,
which the crate's ``regenerate.py`` writes, and the package reads nothing
else: ``str.isalpha``, ``str.isspace`` and ``unicodedata`` answer by the
Unicode of the Python that runs them, which is another in each Python
version. So a word is read alike in every Python, and as the crate reads
it. The tests hold every code point of each table to the ranges the crate
writes into its ``tables.json``.
"""

from __future__ import annotations

import bisect
from typing import Final

from ._tables import ALPHABETIC, LOWERCASE, NUMERIC, UNICODE_VERSION, WHITE_SPACE

__all__ = [
    "UNICODE_VERSION",
    "WHITE",
    "is_alphabetic",
    "is_alphanumeric",
    "is_lowercase",
    "is_numeric",
    "is_white",
    "trimmed",
    "words",
]

_ALPHABETIC_STARTS: Final = tuple(first for first, _ in ALPHABETIC)
_LOWERCASE_STARTS: Final = tuple(first for first, _ in LOWERCASE)
_NUMERIC_STARTS: Final = tuple(first for first, _ in NUMERIC)

WHITE: Final = frozenset(chr(point) for first, last in WHITE_SPACE for point in range(first, last + 1))
"""Every character of White_Space."""


def _within(ranges: tuple[tuple[int, int], ...], starts: tuple[int, ...], character: str) -> bool:
    """Whether ``character`` stands in one of ``ranges``, whose firsts are
    ``starts``."""
    point = ord(character)
    at = bisect.bisect_right(starts, point) - 1
    return at >= 0 and point <= ranges[at][1]


def is_white(character: str) -> bool:
    """Whether ``character`` is white space as Unicode says."""
    return character in WHITE


def is_alphabetic(character: str) -> bool:
    """Whether ``character`` is alphabetic as Unicode's derived property
    says."""
    return _within(ALPHABETIC, _ALPHABETIC_STARTS, character)


def is_lowercase(character: str) -> bool:
    """Whether ``character`` is lowercase as Unicode's derived property
    says."""
    return _within(LOWERCASE, _LOWERCASE_STARTS, character)


def is_numeric(character: str) -> bool:
    """Whether ``character`` is a number of any kind."""
    return _within(NUMERIC, _NUMERIC_STARTS, character)


def is_alphanumeric(character: str) -> bool:
    """Whether ``character`` is alphabetic or a number of any kind."""
    return is_alphabetic(character) or is_numeric(character)


def words(text: str) -> list[str]:
    """The words of ``text``, between runs of white space as Unicode says."""
    spaced = "".join(" " if character in WHITE else character for character in text)
    # Split at the one space alone: a split at any white space would take
    # Python's own, which differs.
    return [word for word in spaced.split(" ") if word]


def words_around(text: str, kept: str) -> list[str]:
    """The words of ``text``, where ``kept`` is part of one word, white space
    and all. It is a marker, and begins and ends with no white space: read
    word by word, one of several words is withheld in half, and grows on
    every pass."""
    found: list[str] = []
    start = at = 0
    while at < len(text):
        if text.startswith(kept, at):
            at += len(kept)
            continue
        if text[at] in WHITE:
            found.append(text[start:at])
            start = at + 1
        at += 1
    found.append(text[start:])
    return [word for word in found if word]


def trimmed(text: str) -> str:
    """``text`` without the white space at either end, as Unicode says."""
    start = 0
    end = len(text)
    while start < end and text[start] in WHITE:
        start += 1
    while end > start and text[end - 1] in WHITE:
        end -= 1
    return text[start:end]
