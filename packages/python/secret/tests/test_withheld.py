"""A line is withheld as the crate withholds it, where the vectors leave a
case out."""

from __future__ import annotations

import pytest

from lunarlight.secret import REDACTED, withheld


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
