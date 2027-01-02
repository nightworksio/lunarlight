"""An instant as it crosses: what is finer than a millisecond is cut one way,
and an instant out of range is never another one."""

from __future__ import annotations

from datetime import UTC, datetime, timedelta, timezone

import pytest

from lunarlight_native import Failure, _native, asked_at, instant_read, instant_written, kept_until, moment_of
from lunarlight_testing import Offsetless

EPOCH = datetime(1970, 1, 1, tzinfo=UTC)
MICROSECOND = timedelta(microseconds=1)
LAST = 253_402_207_200_999
"""The last instant the engine holds, in milliseconds since the Unix epoch."""


def test_what_is_asked_at_is_cut_toward_the_past() -> None:
    assert asked_at(EPOCH + timedelta(milliseconds=1500)) == 1500
    assert asked_at(EPOCH + timedelta(microseconds=1999)) == 1
    assert asked_at(EPOCH - MICROSECOND) == -1
    assert asked_at(EPOCH.astimezone(timezone(timedelta(hours=5)))) == 0
    assert instant_written(EPOCH + timedelta(seconds=2)) == {"milliseconds": 2000}


def test_what_is_kept_until_is_cut_to_the_next_millisecond() -> None:
    assert kept_until(EPOCH + timedelta(milliseconds=1500)) == 1500
    assert kept_until(EPOCH + timedelta(microseconds=1001)) == 2
    assert kept_until(EPOCH - MICROSECOND) == 0
    assert kept_until(datetime.max.replace(tzinfo=UTC)) == LAST


def test_the_last_instant_is_the_last_the_engine_holds() -> None:
    learned = _native.Learned("{}", 4)
    learned.keep_until(b"hunter2", None, LAST)
    with pytest.raises(Failure):
        learned.keep_until(b"hunter2", None, LAST + 1)
    with pytest.raises(Failure):
        learned.keep(b"hunter2", None, LAST + 1)


@pytest.mark.parametrize("cut", [asked_at, kept_until, instant_written])
def test_a_moment_that_is_no_instant_is_refused(cut: object) -> None:
    assert callable(cut)
    for naive in (datetime(2027, 1, 15, 8), datetime(2027, 1, 15, 8, tzinfo=Offsetless())):
        with pytest.raises(ValueError, match="no instant"):
            cut(naive)
    for other in (1_800_000_000, 1_800_000_000.5, "2027-01-15T08:00:00Z", None):
        with pytest.raises(TypeError, match="an instant is a datetime"):
            cut(other)


def test_an_instant_is_read_as_it_is_answered() -> None:
    assert moment_of(-1) == EPOCH - timedelta(milliseconds=1)
    assert moment_of(LAST).year == 9999
    assert instant_read({"milliseconds": 1500}) == EPOCH + timedelta(milliseconds=1500)
    first = datetime.min.replace(tzinfo=UTC)
    assert moment_of(asked_at(first)) == first
    before = asked_at(first) - 1
    with pytest.raises(ValueError, match="before the year 1"):
        moment_of(before)
