"""No secret a redactor, a gate or a learner is handed is in the traceback of
what it raises, the locals of its frames among it, as an error reporter shows
one."""

from __future__ import annotations

from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.redact import Gate, Learned, Redactor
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
