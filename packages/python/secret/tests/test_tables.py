"""The words a name is read by are the crate's, in its order."""

from __future__ import annotations

import pytest

from lunarlight.secret import KEY_LENGTH, _names, _withheld
from lunarlight_testing import tables


@pytest.mark.parametrize(
    ("crate", "key", "own"),
    [
        ("secret", "ACCOUNT_WORDS", _names.ACCOUNT_WORDS),
        ("secret", "COMMIT_WORDS", _names.COMMIT_WORDS),
        ("secret", "CREDENTIAL_WORDS", _names.CREDENTIAL_WORDS),
        ("secret", "KEY_NAMES", _names.KEY_NAMES),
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
    assert tables("secret")["KEY_PREFIXES"] == {
        prefix: {"joints": joints, "least": least} for prefix, (joints, least) in _withheld.KEY_PREFIXES.items()
    }
    assert tables("secret")["KEY_KINDED"] == list(_withheld.KEY_KINDED)


def test_no_text_is_let_go_by_its_length_that_opens_as_a_key_does() -> None:
    opened = [f"{prefix}{'a' * least}" for prefix, (_, least) in _withheld.KEY_PREFIXES.items()]
    assert min(map(len, opened)) == _withheld._SHORTEST_KEY
    assert KEY_LENGTH > _withheld._SHORTEST_KEY
