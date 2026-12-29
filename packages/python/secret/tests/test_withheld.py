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
    read = f"refused https://ana:{'x' * 990}@host.example{space}"
    assert len(read) == 1024
    assert excerpt(f"{read}tail", 256) == f"refused https://{REDACTED}@host.example{space}"


def test_a_text_read_whole_keeps_its_last_word() -> None:
    ended = f"refused https://ana:{'x' * 900}@host.example tail"
    assert excerpt(ended, 256) == f"refused https://{REDACTED}@host.example tail"
