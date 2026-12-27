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
"""The longest one text may take, in seconds."""

PIECES = [
    piece
    for case, text in read("secret")
    if case.startswith("repeated/")
    for piece in vector(text, "secret", case)[0]["repeated"]
]


@pytest.mark.parametrize("front", ["", "a"])
@pytest.mark.parametrize("piece", PIECES)
def test_a_long_text_is_read_once(piece: str, front: str) -> None:
    text = front * LONG + piece * (LONG // len(piece))
    start = time.perf_counter()
    withheld(text)
    withheld_text(text)
    SecretText.of(f"https://a/{text}").without_credentials()
    path_without_credentials(text)
    assert time.perf_counter() - start < LONGEST


def test_the_pieces_are_asked() -> None:
    assert PIECES
