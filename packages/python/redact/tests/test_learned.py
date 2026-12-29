"""What values learned refuse before the engine is asked, and that threads
share them."""

from __future__ import annotations

import time
from datetime import UTC, datetime

import pytest

from lunarlight.redact import Learned, spellings
from lunarlight.secret import Secret
from lunarlight_testing import Offsetless, at_once


def test_a_moment_without_an_offset_is_no_instant() -> None:
    learned = Learned(8)
    for naive in (datetime(2026, 12, 14, 13), datetime(2026, 12, 14, 13, tzinfo=Offsetless())):
        with pytest.raises(ValueError, match="no instant"):
            learned.keep_until(Secret("hunter2hunter2"), naive)


def test_a_learner_says_how_many_values_are_many() -> None:
    assert Learned(8).many() == 4096
    learned = Learned(8).crowded_past(1)
    learned.keep(Secret("hunter2hunter2"))
    learned.keep(Secret("swordfish-swordfish"))
    assert learned.crowded() == 2
    assert learned.many() == 1


def test_threads_share_what_is_learned_by_a_clock_that_lets_another_run() -> None:
    def clock() -> datetime:
        time.sleep(0.001)
        return datetime(2026, 12, 14, 13, tzinfo=UTC)

    learned = Learned(8).timed(clock)

    def learn(name: str) -> None:
        for at in range(20):
            learned.keep(Secret(f"{name}-{at}-hunter2"))
            assert f"{name}-{at}" not in learned.redactor().text(f"it is {name}-{at}-hunter2")

    at_once([lambda: learn("one"), lambda: learn("two"), lambda: learn("three")])


def test_a_value_handed_as_bytes_is_learned_as_the_text_it_is() -> None:
    learned = Learned(8)
    learned.keep(Secret(b"hunter2hunter2"))
    learned.keep_until(Secret(b"swordfish-swordfish"), datetime(2099, 1, 1, tzinfo=UTC))
    shown = learned.redactor().text("a hunter2hunter2 and a swordfish-swordfish")
    assert "hunter2hunter2" not in shown
    assert "swordfish-swordfish" not in shown


def test_a_value_that_is_no_text_has_no_spelling() -> None:
    with pytest.raises(ValueError, match="expose_bytes"):
        spellings(Secret(bytes(range(256))))
