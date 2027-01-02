"""What a zone says beside the vectors: a zone read from its file, how it
shows itself, and what a request written wrong is refused with."""

from __future__ import annotations

import struct
from collections.abc import Callable
from datetime import UTC, datetime, timedelta

import pytest

from lunarlight.schedule import Gap, Zone, interval


def two_hours_ahead() -> bytes:
    """A zone two hours ahead of UTC all year, as its file has it: the header
    of version 1 with one type of time, the same of version 2, and the rule
    after the last change, which is none."""

    def block() -> bytes:
        counts = struct.pack(">6I", 0, 0, 0, 0, 1, 4)
        return b"TZif2" + bytes(15) + counts + struct.pack(">i", 7200) + b"\x00\x00" + b"EET\x00"

    return block() + block() + b"\nEET-2\n"


def test_a_zone_is_read_from_its_file() -> None:
    zone = Zone.tzif(two_hours_ahead())
    after = datetime(2026, 1, 1, 0, 30, tzinfo=UTC)
    assert zone.fires("30 2 * * *", after, 2) == [after + timedelta(days=1), after + timedelta(days=2)]
    assert zone.instant("2026-01-01T02:00:00", Gap.SHIFT) == datetime(2026, 1, 1, tzinfo=UTC)
    assert repr(zone) == "Zone(tzif)"


def test_a_zone_by_its_name_shows_its_name() -> None:
    assert repr(Zone.named("Europe/Amsterdam")) == "Zone('Europe/Amsterdam')"


def test_what_is_no_zone_or_no_time_is_refused() -> None:
    with pytest.raises(ValueError, match="no time zone's file"):
        Zone.tzif(b"Europe/Amsterdam")
    with pytest.raises(ValueError, match="names no such zone"):
        Zone.named("Nowhere/At-All")
    utc = Zone.named("UTC")
    with pytest.raises(ValueError, match="YYYY-MM-DDTHH:MM:SS"):
        utc.instant("noon")


def test_a_moment_without_an_offset_is_no_instant() -> None:
    zone = Zone.named("UTC")
    naive = datetime(2026, 1, 1)
    asks: list[Callable[[], object]] = [
        lambda: interval(5, naive, 1),
        lambda: zone.fires("30 2 * * *", naive, 1),
        lambda: zone.quiet("22:00-07:00", [naive]),
        lambda: zone.weekly("Mon 22:00-07:00", [naive]),
    ]
    for ask in asks:
        with pytest.raises(ValueError, match="no instant"):
            ask()


def test_a_stretch_that_starts_before_the_year_1_is_refused() -> None:
    utc = Zone.named("UTC")
    first_night = datetime(1, 1, 1, 1, tzinfo=UTC)
    with pytest.raises(ValueError, match="before the year 1"):
        utc.quiet("22:00-07:00", [first_night])
