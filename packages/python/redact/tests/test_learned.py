"""What values learned refuse before the engine is asked."""

from __future__ import annotations

from datetime import datetime

import pytest

from lunarlight.redact import Learned
from lunarlight.secret import Secret
from lunarlight_testing import Offsetless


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
