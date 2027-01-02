"""A text is read once, whatever it repeats: it is a stranger's, and one that is
read again for each piece of it costs the square of its length."""

from __future__ import annotations

import time

import pytest

from lunarlight.secret import SecretText, path_without_credentials, withheld, withheld_text
from lunarlight_testing import read, vector

LONG = 200_000
"""How long a text is, which is read in a small part of ``LONGEST``, and in many
times it once for each piece."""

LONGEST = 5.0
"""The longest one text may take, in seconds, where its time is not held to
that of a shorter one."""

GROWTH = 10
"""The most times longer a text four times as long may take, as it does on a
machine, or under a tracer, that is slow for every text: one read again for
each piece takes sixteen times as long."""

PIECES = [
    piece
    for case, text in read("secret")
    if case.startswith("repeated/")
    for piece in vector(text, "secret", case)[0]["repeated"]
]


@pytest.mark.parametrize("front", ["", "a"])
@pytest.mark.parametrize("piece", PIECES)
def test_a_long_text_is_read_once(piece: str, front: str) -> None:
    took = seconds(piece, front, LONG)
    assert took < LONGEST or took < GROWTH * seconds(piece, front, LONG // 4)


def seconds(piece: str, front: str, long: int) -> float:
    """How long a text of ``piece`` behind ``front`` takes the process, each
    ``long``."""
    text = front * long + piece * (long // len(piece))
    start = time.process_time()
    withheld(text)
    withheld_text(text)
    SecretText.of(f"https://a/{text}").without_credentials()
    path_without_credentials(text)
    return time.process_time() - start


def test_the_pieces_are_asked() -> None:
    assert PIECES
