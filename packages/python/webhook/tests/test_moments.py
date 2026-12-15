"""What a moment handed to the engine is refused as before it is asked."""

from __future__ import annotations

from datetime import UTC, datetime

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import Key, sign
from lunarlight_testing import Offsetless

KEY = Key(Secret("not-a-real-key-made-for-this-test"))


def test_a_moment_without_an_offset_is_no_instant() -> None:
    for naive in (datetime(2026, 12, 14, 13), datetime(2026, 12, 14, 13, tzinfo=Offsetless())):
        with pytest.raises(ValueError, match="no instant"):
            sign(body=b"{}", key=KEY, at=naive, vendor="stripe")


def test_a_moment_with_its_offset_is_signed_at() -> None:
    assert sign(body=b"{}", key=KEY, at=datetime(2026, 12, 14, 13, tzinfo=UTC), vendor="stripe")
