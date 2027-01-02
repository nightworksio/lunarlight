"""What values learned refuse before the engine is asked, and that threads
share them."""

from __future__ import annotations

import time
from collections.abc import Callable
from datetime import UTC, datetime, timedelta

import pytest

from lunarlight.redact import Learned, spellings
from lunarlight.secret import Secret, SecretText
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


def test_a_clock_that_calls_back_into_its_own_learned_waits_for_nothing() -> None:
    inside: list[Learned] = []

    def clock() -> datetime:
        if inside:
            inside.pop().keep(Secret("told-by-the-clock-itself"))
        return datetime(2026, 12, 14, 13, tzinfo=UTC)

    learned = Learned(8).timed(clock)
    inside.append(learned)

    def keep() -> None:
        learned.keep(Secret("hunter2hunter2"))

    at_once([keep], seconds=10)
    shown = learned.redactor().text("hunter2hunter2 told-by-the-clock-itself")
    assert "hunter2hunter2" not in shown
    assert "told-by-the-clock-itself" not in shown


def test_a_clock_that_raises_lets_no_value_go() -> None:
    def clock() -> datetime:
        raise RuntimeError("no time")

    learned = Learned(8).retained(1).timed(clock)
    learned.sent(SecretText(["a ", Secret("hunter2hunter2")]))
    learned.keep_until(Secret("swordfish-swordfish"), datetime(2000, 1, 1, tzinfo=UTC))
    shown = learned.redactor().text("hunter2hunter2 swordfish-swordfish")
    assert "hunter2hunter2" not in shown
    assert "swordfish-swordfish" not in shown


def test_a_clock_past_the_last_instant_lets_no_value_go() -> None:
    learned = Learned(8).retained(1).timed(lambda: datetime.max.replace(tzinfo=UTC))
    learned.sent(SecretText(["a ", Secret("hunter2hunter2")]))
    learned.keep_until(Secret("swordfish-swordfish"), datetime(2000, 1, 1, tzinfo=UTC))
    assert learned.redactor().text("hunter2hunter2 swordfish-swordfish") == "[REDACTED] [REDACTED]"


@pytest.mark.parametrize("seconds", [-1, -0.001, float("nan"), float("inf")])
def test_a_length_of_time_below_none_or_of_no_number_is_refused(seconds: float) -> None:
    for setting in (Learned(8).margin, Learned(8).retained):
        with pytest.raises(ValueError, match="the seconds are no duration"):
            setting(seconds)


@pytest.mark.parametrize(("seconds", "held"), [(1, 1), (1.5, 2), (0, 0)])
def test_a_part_of_a_second_is_cut_up_to_the_next(seconds: float, held: int) -> None:
    expires = datetime(2026, 12, 14, 13, tzinfo=UTC)
    now = [expires - timedelta(hours=1)]
    learned = Learned(8).margin(seconds).timed(lambda: now[0])
    learned.keep_until(Secret("hunter2hunter2"), expires)
    now[0] = expires + timedelta(seconds=held, milliseconds=-1)
    assert learned.redactor().text("hunter2hunter2") == "[REDACTED]"
    now[0] = expires + timedelta(seconds=held, milliseconds=1)
    assert learned.redactor().text("hunter2hunter2") == "hunter2hunter2"


def test_what_is_kept_until_past_the_last_instant_is_kept_until_it() -> None:
    learned = Learned(8)
    last = datetime.max.replace(tzinfo=UTC)
    learned.keep_until(Secret("hunter2hunter2"), last)
    learned.sent(SecretText(["a ", Secret("swordfish-swordfish").with_expires(last)]))
    assert learned.redactor().text("hunter2hunter2 swordfish-swordfish") == "[REDACTED] [REDACTED]"


def test_values_are_let_go_by_the_system_s_clock_unless_held_for_good() -> None:
    long_ago = datetime(1970, 1, 1, tzinfo=UTC)
    learned = Learned(8)
    learned.keep_until(Secret("hunter2hunter2"), long_ago)
    assert learned.redactor().text("hunter2hunter2") == "hunter2hunter2"
    held = Learned(8).for_good()
    held.keep_until(Secret("hunter2hunter2"), long_ago)
    assert "hunter2hunter2" not in held.redactor().text("hunter2hunter2")


def test_values_held_for_good_are_timed_again_by_the_clock_they_are_given() -> None:
    timed = Learned(8).for_good().timed(lambda: datetime(2026, 12, 14, 13, tzinfo=UTC))
    timed.keep_until(Secret("hunter2hunter2"), datetime(1970, 1, 1, tzinfo=UTC))
    assert timed.redactor().text("hunter2hunter2") == "hunter2hunter2"


@pytest.mark.parametrize(
    "setting",
    [
        lambda learned: learned.timed(lambda: datetime(2026, 12, 14, 13, tzinfo=UTC)),
        lambda learned: learned.for_good(),
        lambda learned: learned.margin(60),
        lambda learned: learned.retained(60),
        lambda learned: learned.crowded_past(2),
        lambda learned: learned.spelled(),
    ],
    ids=["timed", "for_good", "margin", "retained", "crowded_past", "spelled"],
)
def test_a_setting_is_refused_once_a_value_is_learned(setting: Callable[[Learned], Learned]) -> None:
    learned = setting(Learned(8))
    learned.keep(Secret("hunter2hunter2"))
    with pytest.raises(ValueError, match="set before the first is learned"):
        setting(learned)
    assert "hunter2hunter2" not in learned.redactor().text("hunter2hunter2")
