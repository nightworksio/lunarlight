"""No secret a redactor, a gate or a learner is handed is in the traceback of
what it raises, the locals of its frames among it, as an error reporter shows
one."""

from __future__ import annotations

from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.redact import (
    MARKER,
    Alike,
    Gate,
    Leak,
    Learned,
    Redactor,
    is_reference,
    spelled,
    spellings,
    spellings_in_either_case,
)
from lunarlight.secret import Secret, SecretText
from lunarlight_testing import raising

VALUE = "hunter2-made-for-this-test"
KNOWN = Secret.named("API_TOKEN", VALUE)


class Refusing:
    """An engine whose every call raises, in no frame of Python's own: ``int``
    takes no three values."""

    keep = keep_until = sent = int


NO_SECRET: Any = "no secret"
"""What a caller that checks no types may hand over in place of a secret."""


def refusing() -> Learned:
    learned = Learned(8)
    object.__setattr__(learned, "_native", Refusing())
    return learned


@pytest.mark.parametrize(
    "call",
    [
        lambda: Redactor(marker="", known=[KNOWN], handed=[KNOWN]),
        lambda: Learned(-1, known=[KNOWN]),
        lambda: Gate([KNOWN, NO_SECRET]),
        lambda: refusing().keep(KNOWN),
        lambda: refusing().keep_until(KNOWN, datetime(2026, 12, 14, tzinfo=UTC)),
        lambda: refusing().sent(SecretText(["Bearer ", KNOWN])),
    ],
    ids=["redactor", "learned", "gate", "keep", "keep_until", "sent"],
)
def test_no_traceback_shows_a_secret(call: Callable[[], object]) -> None:
    shown = raising(call)
    assert "lunarlight/redact/__init__.py" in shown
    assert VALUE not in shown


def test_half_of_a_character_beside_a_secret_is_read_as_the_twins_read_it() -> None:
    # A text that is no UTF-8 reads in Python with halves of characters in
    # it, and Python's own error of it would carry the whole text.
    text = f"\udcff {VALUE}"
    redactor = Redactor(known=[KNOWN])
    assert redactor.text(text) == f"\ufffd {MARKER}"
    assert redactor.texts([text]) == [f"\ufffd {MARKER}"]
    assert [secret.expose() for secret in redactor.taken(text)] == [VALUE]
    assert [found.offset for found in redactor.scan(text)] == [4]
    gate = Gate([KNOWN])
    assert gate.finds(text)
    assert not gate.finds("\udcff")
    with pytest.raises(Leak):
        gate.check(text)
    assert gate.redacted(redactor, text).text == f"\ufffd {MARKER}"
    assert Alike().difference_json('"\udcff"', '"\ufffd"') is None
    assert spelled("\udcff", "base64") == "77+9"
    assert not is_reference("API_TOKEN\udcff")


def test_a_spelling_of_a_bound_secret_is_bound_where_the_secret_is() -> None:
    bound = KNOWN.only_to(["api.example"])
    spelled_out = [*spellings(bound), *spellings_in_either_case(bound)]
    assert spelled_out
    for one in spelled_out:
        assert (one.name, one.bound) == ("API_TOKEN", bound.bound)
    assert all(one.bound is None for one in spellings(KNOWN))


def test_a_spelling_goes_where_its_secret_may_for_as_long_as_it_may() -> None:
    held = KNOWN.only_to(["api.example.com"]).with_expires(datetime(2027, 1, 1, tzinfo=UTC))
    spelled_all = [*spellings(held), *spellings_in_either_case(held)]
    assert spelled_all
    for spelling in spelled_all:
        assert spelling.name == "API_TOKEN"
        assert spelling.bound == held.bound
        assert spelling.expires == held.expires
