"""Nothing prints a credential: the rules of a token hold what was issued
with it as secrets, a refusal's traceback shows none, and a token with
half of a character is refused without being shown."""

from __future__ import annotations

import pickle
from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.openid import Refused, Rules, check, screen
from lunarlight.secret import Secret
from lunarlight_testing import raising

VALUE = "not-a-real-token-made-for-this-test"
AT = datetime(2026, 12, 14, 13, tzinfo=UTC)
RULES = Rules(issuers=["https://issuer.example"], audiences=["app"], access_token=Secret(VALUE))


@pytest.mark.parametrize(
    "name", ["party", "nonce", "access_token", "code", "require_hashes", "max_age", "lifetime", "claims"]
)
def test_a_rule_that_is_none_is_no_rule_left_out(name: str) -> None:
    stated: dict[str, Any] = {name: None}
    with pytest.raises(TypeError, match=f"{name} is None"):
        Rules(issuers=["https://issuer.example"], audiences=["app"], **stated)


def test_the_rules_show_no_credential_issued_with_the_token() -> None:
    rules = Rules(
        issuers=["https://issuer.example"],
        audiences=["app"],
        access_token=Secret(VALUE),
        code=Secret.named("CODE", VALUE),
    )
    for shown in (str(rules), repr(rules), f"{rules}", f"{[rules]}"):
        assert VALUE not in shown
        assert "[REDACTED" in shown
    with pytest.raises(TypeError):
        pickle.dumps(rules)


@pytest.mark.parametrize(
    "call",
    [
        lambda: check(Secret(VALUE), jwks={"keys": []}, rules=RULES, clock=lambda: AT),
        lambda: screen(Secret(VALUE), rules=RULES, clock=lambda: AT),
        lambda: check(VALUE, jwks={"keys": []}, rules=RULES, clock=lambda: AT),
        lambda: screen(VALUE, rules=RULES, clock=lambda: AT),
    ],
    ids=["check", "screen", "check_text", "screen_text"],
)
def test_no_traceback_of_a_refusal_shows_a_credential(call: Callable[[], object]) -> None:
    shown = raising(call)
    assert "lunarlight/openid/__init__.py" in shown
    assert VALUE not in shown


def test_no_traceback_of_a_clock_that_raises_shows_a_credential() -> None:
    def stopped() -> datetime:
        raise OSError("the clock is not reachable")

    calls: list[Callable[[], object]] = [
        lambda: check(VALUE, jwks={"keys": []}, rules=RULES, clock=stopped),
        lambda: screen(VALUE, rules=RULES, clock=stopped),
    ]
    for call in calls:
        shown = raising(call)
        assert "the clock is not reachable" in shown
        assert VALUE not in shown


def test_a_token_with_half_of_a_character_is_refused_and_not_shown() -> None:
    # Python's own error of such a text carries all of it.
    token = f"{VALUE}\udcff"
    for call in (
        lambda: screen(token, rules=RULES, clock=lambda: AT),
        lambda: check(token, jwks={"keys": []}, rules=RULES, clock=lambda: AT),
    ):
        with pytest.raises(Refused) as refused:
            call()
        assert refused.value.reason == refused.value.kind == "malformed"
        assert VALUE not in repr(refused.value)
