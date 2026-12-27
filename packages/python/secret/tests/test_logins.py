"""The logins of a long text are found without looking at a character of it
again and again."""

from __future__ import annotations

import pytest

from lunarlight.secret._withheld import Logins

MOST = 18
"""The most that is looked at for each character: once by each that looks, and
where one ends."""


@pytest.mark.parametrize("piece", ["://", "a:b", "@", "1:1", "a:b/@", "%3A%2F%2Fa:1", " ", "[", "?"])
def test_a_text_of_many_addresses_is_looked_at_once(piece: str) -> None:
    text = piece * (65_536 // len(piece))
    logins = Logins(text)
    for start in range(len(text)):
        logins.ends(start)
    assert logins.looked <= MOST * len(text)
