"""A line is withheld as the crate withholds it, where the vectors leave a
case out."""

from __future__ import annotations

import pytest

from lunarlight.secret import REDACTED, Withholder, excerpt, withheld


@pytest.mark.parametrize(
    ("line", "shown"),
    [
        ("password: correct horse battery staple", f"password: {REDACTED}"),
        ("passphrase=correct horse battery", f"passphrase= {REDACTED}"),
        ("tokens: two words", f"tokens: {REDACTED}"),
    ],
)
def test_a_passphrase_under_a_credentials_name_in_small_letters_is_withheld_whole(line: str, shown: str) -> None:
    assert withheld(line) == shown


@pytest.mark.parametrize(
    "line",
    [
        "Password: the account is locked until tomorrow",
        "Secret: the vault answered nothing",
        "session: the cookie had expired",
        "passwordless: the link was sent",
    ],
)
def test_a_sentence_after_a_name_keeps_its_words(line: str) -> None:
    assert withheld(line) == line


def test_a_word_that_runs_past_what_is_read_is_withheld_where_the_excerpt_reaches_it() -> None:
    # A JWT is known by the `.` after its claims, which is past what is read.
    token = f"eyJhbGciOiJIUzI1NiJ9.eyJ{'x' * 1100}.c2lnbmF0dXJl"
    assert excerpt(f"refused {token}", 256) == f"refused {REDACTED}"
    assert excerpt(f"refused {token}", 5) == "refus"
    assert excerpt("z" * 2000, 300) == REDACTED
    worded = Withholder.of("(set, not shown)")
    assert worded is not None
    assert worded.excerpt("z" * 2000, 300) == "(set, not shown)"


@pytest.mark.parametrize("space", [" ", "\u3000"])
def test_a_text_whose_read_ends_in_white_space_keeps_its_last_word(space: str) -> None:
    read = f"refused https://ana:{'x' * 986}@host.example and{space}"
    assert len(read) == 1024
    # A line with a credential in it is written again without the space at its end.
    assert excerpt(f"{read}tail", 256) == f"refused https://{REDACTED}@host.example and"


def test_a_text_read_whole_keeps_its_last_word() -> None:
    ended = f"refused https://ana:{'x' * 900}@host.example tail"
    assert excerpt(ended, 256) == f"refused https://{REDACTED}@host.example tail"


TOKEN = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl"


@pytest.mark.parametrize(
    ("line", "shown"),
    [
        (f"cookie session-{TOKEN}", f"cookie session-{REDACTED}"),
        (f"my_app-session_{TOKEN}", f"my_app-session_{REDACTED}"),
        (f"a_b-c_d-{TOKEN}", f"a_b-c_d-{TOKEN}"),
        ("{\\u0022jwt\\u0022:\\u0022" + TOKEN + "\\u0022}", "{\\u0022jwt\\u0022:\\u0022" + REDACTED + "\\u0022}"),
        (f"\\u002{TOKEN}", f"\\u002{TOKEN}"),
        (f"x1234{TOKEN}", f"x1234{TOKEN}"),
    ],
)
def test_a_jwt_behind_a_glued_name_or_a_json_escape_is_withheld(line: str, shown: str) -> None:
    assert withheld(line) == shown


def test_starts_of_a_token_glued_one_to_the_next_are_read_once() -> None:
    glued = "-eyJ_eyJ" * 25_000
    assert withheld(glued) == glued
    named = "a-eyJhbGciOiIifQ" * 12_500 + ".eyJ"
    assert withheld(named) == named
