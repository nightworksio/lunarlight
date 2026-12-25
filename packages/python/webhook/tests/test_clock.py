"""A check reads the time through the clock it is handed, which it asks
once, and through the host's where it is handed none."""

from __future__ import annotations

import base64
from collections.abc import Callable
from datetime import UTC, datetime, timedelta

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import (
    Clock,
    IdTokenRules,
    Key,
    Refused,
    Timing,
    check_bot_framework,
    check_id_token,
    screen_id_token,
    sign,
    verify,
    verify_token,
)
from lunarlight_testing import Offsetless

# Standard Webhooks' prefix before a key made up for these tests, which
# reads as what it is.
KEY = Key(Secret("whsec_" + base64.b64encode(b"not a real key, made for these tests").decode()))
AT = datetime(2027, 1, 15, 8, tzinfo=UTC)
BODY = b'{"event":"order.paid"}'
VENDOR = "standard_webhooks"
RULES = IdTokenRules(issuers=["https://issuer.example"], audiences=["app"])


class Counted:
    """A clock stopped at ``at``, which counts how often it is asked."""

    def __init__(self, at: datetime | str) -> None:
        self.at = at
        self.asked = 0

    def __call__(self) -> datetime | str:
        self.asked += 1
        return self.at


def signed(at: datetime) -> list[tuple[str, str]]:
    return sign(body=BODY, key=KEY, at=at, vendor=VENDOR, id="msg_1")


def timing(headers: list[tuple[str, str]], clock: Clock) -> Timing | None:
    """Which time of the delivery ``clock`` refuses, where it refuses one."""
    with pytest.raises(Refused) as refused:
        verify(body=BODY, headers=headers, keys=[KEY], clock=clock, vendor=VENDOR)
    assert refused.value.kind == "outside_tolerance"
    return refused.value.timing


def test_a_delivery_is_judged_at_the_time_its_clock_tells() -> None:
    headers = signed(AT)
    clock = Counted(AT)
    assert verify(body=BODY, headers=headers, keys=[KEY], clock=clock, vendor=VENDOR).until is not None
    assert clock.asked == 1
    assert timing(headers, Counted(AT + timedelta(days=1))) is Timing.EXPIRED
    assert timing(headers, Counted(AT - timedelta(days=1))) is Timing.ISSUED_AHEAD


def test_a_clock_tells_the_time_as_text_too() -> None:
    headers = signed(AT)
    assert verify(body=BODY, headers=headers, keys=[KEY], clock=lambda: "2027-01-15T08:00:00Z", vendor=VENDOR)
    assert timing(headers, lambda: "2027-01-16T08:00:00Z") is Timing.EXPIRED


def test_the_hosts_clock_is_read_where_none_is_handed() -> None:
    assert verify(body=BODY, headers=signed(datetime.now(UTC)), keys=[KEY], vendor=VENDOR).until is not None
    for at, refused_as in ((timedelta(days=-1), Timing.EXPIRED), (timedelta(days=1), Timing.ISSUED_AHEAD)):
        headers = signed(datetime.now(UTC) + at)
        with pytest.raises(Refused) as refused:
            verify(body=BODY, headers=headers, keys=[KEY], vendor=VENDOR)
        assert refused.value.timing is refused_as


def test_a_clock_that_tells_no_instant_is_refused_before_the_engine_is_asked() -> None:
    headers = signed(AT)
    for naive in (datetime(2027, 1, 15, 8), datetime(2027, 1, 15, 8, tzinfo=Offsetless())):
        clock = Counted(naive)
        with pytest.raises(ValueError, match="no instant"):
            verify(body=BODY, headers=headers, keys=[KEY], clock=clock, vendor=VENDOR)
        assert clock.asked == 1


def test_what_a_clock_raises_is_raised_from_the_check() -> None:
    def stopped() -> datetime:
        raise OSError("the clock is not reachable")

    headers = signed(AT)
    with pytest.raises(OSError, match="the clock is not reachable"):
        verify(body=BODY, headers=headers, keys=[KEY], clock=stopped, vendor=VENDOR)


def test_every_check_of_a_token_asks_its_clock_once() -> None:
    token = "not.a.token"
    headers = [("Authorization", "Bearer " + token)]
    keys = '{"keys":[]}'
    checks: dict[str, Callable[[Clock], object]] = {
        "verify_token": lambda clock: verify_token(
            headers=headers, jwks=keys, audience="app", email="it@example.com", clock=clock
        ),
        "check_id_token": lambda clock: check_id_token(token, jwks=keys, rules=RULES, clock=clock),
        "screen_id_token": lambda clock: screen_id_token(token, rules=RULES, clock=clock),
        "check_bot_framework": lambda clock: check_bot_framework(
            headers=headers, jwks=keys, app_id="app", channel="msteams", clock=clock
        ),
    }
    for name, check in checks.items():
        clock = Counted(AT)
        with pytest.raises(Refused):
            check(clock)
        assert clock.asked == 1, name
