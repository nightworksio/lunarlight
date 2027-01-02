"""Where a name ends and a sentence begins: what is read as a setting's name,
and as the name of a credential, at the edges of each."""

from __future__ import annotations

import pytest

from lunarlight.secret._names import is_a_key_name, names_a_field, reads_as_name, reads_as_setting


def test_a_name_is_one_word_of_the_characters_names_are_built_from() -> None:
    assert reads_as_name("db.pool-size_2")
    for text in ("", "a b", "a:b"):
        assert not reads_as_name(text)


@pytest.mark.parametrize(
    ("word", "field"),
    [
        ("token", False),
        ("Token", False),
        ("T", False),
        ("tOken", True),
        ("toKen", True),
        ("TOKEN", True),
        ("2token", True),
        ("token2", True),
        ("api_token", True),
    ],
)
def test_a_field_s_name_changes_case_within_or_holds_what_no_word_does(word: str, field: bool) -> None:
    assert names_a_field(word) is field


@pytest.mark.parametrize(
    ("name", "value", "setting"),
    [
        ("Token", "x1", True),
        ("Token", "", False),
        ("Token", "two words", False),
        ("token", "two words", True),
        ("Password", "two words", False),
        ("password", "two words", True),
        ("garden", "two words", False),
        ("", "two words", False),
    ],
)
def test_one_word_makes_a_setting_and_so_does_a_credential_s_name_in_small_letters(
    name: str, value: str, setting: bool
) -> None:
    assert reads_as_setting(name, value) is setting


def test_a_route_s_placeholder_is_a_name_where_it_is_closed() -> None:
    assert is_a_key_name("{key}")
    assert is_a_key_name("API-Keys")
    for text in ("xkey}", "{keyx", "{keys", "my-secret-9f2"):
        assert not is_a_key_name(text)
