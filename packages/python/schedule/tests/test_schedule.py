"""What a zone says beside the vectors: a zone read from its file, how it
shows itself, and what a request written wrong is refused with."""

from __future__ import annotations

import struct

import pytest

from lunarlight.schedule import Gap, Zone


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
    assert zone.fires("30 2 * * *", "2026-01-01T00:30:00Z", 2) == ["2026-01-02T00:30:00Z", "2026-01-03T00:30:00Z"]
    assert zone.instant("2026-01-01T02:00:00", Gap.SHIFT) == "2026-01-01T00:00:00Z"
    assert repr(zone) == "Zone(tzif)"


def test_a_zone_by_its_name_shows_its_name() -> None:
    assert repr(Zone.named("Europe/Amsterdam")) == "Zone('Europe/Amsterdam')"


def test_what_is_no_zone_or_no_time_is_refused() -> None:
    with pytest.raises(ValueError, match="no time zone's file"):
        Zone.tzif(b"Europe/Amsterdam")
    with pytest.raises(ValueError, match="names no such zone"):
        Zone.named("Nowhere/At-All")
    with pytest.raises(ValueError, match="YYYY-MM-DDTHH:MM:SS"):
        Zone.named("UTC").instant("noon")
