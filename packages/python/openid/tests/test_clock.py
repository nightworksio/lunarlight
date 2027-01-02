"""A check reads the time through the clock it is handed, which it asks
once, and through the host's where it is handed none."""

from __future__ import annotations

from collections.abc import Callable
from datetime import UTC, datetime

import pytest

from lunarlight.openid import Clock, Refused, Rules, Timing, check, screen
from lunarlight_testing import Offsetless

AT = datetime(2027, 1, 15, 8, tzinfo=UTC)
RULES = Rules(issuers=["https://issuer.example"], audiences=["app"])
TOKEN = "not.a.token"
KEYS = '{"keys":[]}'


class Counted:
    """A clock stopped at ``at``, which counts how often it is asked."""

    def __init__(self, at: datetime) -> None:
        self.at = at
        self.asked = 0

    def __call__(self) -> datetime:
        self.asked += 1
        return self.at


CHECKS: dict[str, Callable[[Clock], object]] = {
    "check": lambda clock: check(TOKEN, jwks=KEYS, rules=RULES, clock=clock),
    "screen": lambda clock: screen(TOKEN, rules=RULES, clock=clock),
}


@pytest.mark.parametrize("name", list(CHECKS))
def test_every_check_asks_its_clock_once(name: str) -> None:
    clock = Counted(AT)
    with pytest.raises(Refused) as refused:
        CHECKS[name](clock)
    assert refused.value.reason == "malformed"
    assert isinstance(refused.value.what, str)
    assert refused.value.timing is None
    assert clock.asked == 1


@pytest.mark.parametrize("name", list(CHECKS))
def test_a_clock_that_tells_no_instant_is_refused_before_the_engine_is_asked(name: str) -> None:
    for naive in (datetime(2027, 1, 15, 8), datetime(2027, 1, 15, 8, tzinfo=Offsetless())):
        clock = Counted(naive)
        with pytest.raises(ValueError, match="no instant"):
            CHECKS[name](clock)
        assert clock.asked == 1


@pytest.mark.parametrize("name", list(CHECKS))
def test_a_clock_past_the_last_instant_is_refused(name: str) -> None:
    with pytest.raises(ValueError, match=r".") as refused:
        CHECKS[name](lambda: datetime.max.replace(tzinfo=UTC))
    assert not isinstance(refused.value, Refused)


def test_what_a_clock_raises_is_raised_from_the_check() -> None:
    def stopped() -> datetime:
        raise OSError("the clock is not reachable")

    with pytest.raises(OSError, match="the clock is not reachable"):
        check(TOKEN, jwks=KEYS, rules=RULES, clock=stopped)


def test_the_timings_are_named_as_every_language_names_them() -> None:
    assert Timing("not_yet") is Timing.NOT_YET
    assert str(Timing.EXPIRED) == "expired"
