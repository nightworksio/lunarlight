"""The logins of a long text are found without looking at a character of it
again and again."""

from __future__ import annotations

import itertools
import re
from typing import cast

import pytest

from lunarlight.secret import _withheld
from lunarlight.secret._withheld import Logins, _Ahead, _LastAt

ASKED = ["_COLON", "_HOST_ENDS", "_NO_DIGIT", "_PATH_OPENS", "_WORD_ENDS"]
"""What a login is found by, each looked for from where the last was on."""


class Looking:
    """A pattern that keeps from where to where it was looked for."""

    def __init__(self, pattern: re.Pattern[str]) -> None:
        self.pattern = pattern
        self.looked: list[tuple[int, int]] = []

    def search(self, text: str, start: int) -> re.Match[str] | None:
        found = self.pattern.search(text, start)
        self.looked.append((start, len(text) if found is None else found.start()))
        return found


class Looked(str):
    """A text that keeps from where to where an ``@`` was looked for."""

    def __init__(self, _text: str) -> None:
        self.looked: list[tuple[int, int]] = []

    def rfind(self, wanted: str, start: int, ends: int) -> int:  # type: ignore[override]
        self.looked.append((start, ends))
        return super().rfind(wanted, start, ends)


@pytest.mark.parametrize("piece", ["://", "a:b", "@", "1:1", "a:b/@", "%3A%2F%2Fa:1", " ", "[", "?"])
def test_a_text_of_many_addresses_is_looked_at_once(piece: str, monkeypatch: pytest.MonkeyPatch) -> None:
    looking = {name: Looking(getattr(_withheld, name)) for name in ASKED}
    for name, pattern in looking.items():
        monkeypatch.setattr(_withheld, name, pattern)
    text = Looked(piece * (16_384 // len(piece)))
    logins = Logins(text)
    for start in range(len(text)):
        logins.ends(start)
    for name, pattern in looking.items():
        assert each_behind_the_last(pattern.looked), name
    # An `@` is looked for in an authority and in the host behind it, each
    # once.
    assert sum(ends - start for start, ends in text.looked) <= 2 * len(text)


def each_behind_the_last(looked: list[tuple[int, int]]) -> bool:
    """Whether none of ``looked`` holds a place of the one before it."""
    return all(ended < start for (_, ended), (start, _) in itertools.pairwise(looked))


def test_a_match_is_kept_until_it_is_passed() -> None:
    pattern = Looking(re.compile("@"))
    ahead = _Ahead("a@b@c", cast("re.Pattern[str]", pattern))
    assert [ahead(start) for start in (0, 1, 2, 3, 4, 5)] == [1, 1, 3, 3, 5, 5]
    assert pattern.looked == [(0, 1), (2, 3), (4, 5)]


def test_the_last_at_sign_is_looked_for_once_for_each_end() -> None:
    text = Looked("a@b@c/@")
    last = _LastAt(text)
    assert [last(start, 5) for start in (0, 1, 3, 4)] == [3, 3, 3, None]
    assert [last(start, 7) for start in (6, 7)] == [6, None]
    assert text.looked == [(0, 5), (6, 7)]
