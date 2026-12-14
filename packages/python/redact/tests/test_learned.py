"""What values learned refuse before the engine is asked."""

from __future__ import annotations

from datetime import datetime, timedelta, tzinfo

import pytest

from lunarlight.redact import Learned
from lunarlight.secret import Secret


class _Offsetless(tzinfo):
    """A zone that names no offset from UTC, which leaves a moment naive."""

    def utcoffset(self, dt: datetime | None) -> timedelta | None:
        return None

    def dst(self, dt: datetime | None) -> timedelta | None:
        return None

    def tzname(self, dt: datetime | None) -> str | None:
        return None


def test_a_moment_without_an_offset_is_no_instant() -> None:
    learned = Learned(8)
    for naive in (datetime(2026, 12, 14, 13), datetime(2026, 12, 14, 13, tzinfo=_Offsetless())):
        with pytest.raises(ValueError, match="no instant"):
            learned.keep_until(Secret("hunter2hunter2"), naive)
