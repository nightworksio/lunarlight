"""The words a name is read by are the crate's, in its order."""

from __future__ import annotations

import pytest

from lunarlight.secret import KEY_LENGTH, _names, _withheld
from lunarlight_testing import tables


@pytest.mark.parametrize(
    ("crate", "key", "own"),
    [
        ("secret", "ACCOUNT_WORDS", _names.ACCOUNT_WORDS),
        ("secret", "CREDENTIAL_WORDS", _names.CREDENTIAL_WORDS),
        ("secret", "SECRET_HEADERS", _names.SECRET_HEADERS),
        ("secret", "SEGMENT_WORDS", _names.SEGMENT_WORDS),
        ("secret", "WHOLE_WORDS", _names.WHOLE_WORDS),
        ("redact", "CREDENTIAL_ENDINGS", _names.CREDENTIAL_ENDINGS),
    ],
)
def test_the_words_of_a_name_are_the_crates(crate: str, key: str, own: tuple[str, ...]) -> None:
    assert list(own) == tables(crate)[key]


def test_the_shortest_key_is_the_crates() -> None:
    assert tables("secret")["KEY_LENGTH"] == KEY_LENGTH


def test_what_tells_a_key_from_a_name_is_the_crates() -> None:
    assert tables("secret")["KEY_PIECES"] == _withheld.KEY_PIECES
