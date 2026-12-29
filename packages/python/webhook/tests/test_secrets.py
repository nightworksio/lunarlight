"""Nothing prints a key: a Key and a PrivateKey are shown as the secret they
were made from, and are not pickled, and the rules of an ID token hold what
was issued with it as secrets."""

from __future__ import annotations

import hashlib
import hmac
import pickle
from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import (
    IdTokenRules,
    Key,
    PrivateKey,
    Refused,
    check_id_token,
    screen_id_token,
    sign,
    verify,
    verify_token,
)
from lunarlight_testing import raising

VALUE = "not-a-real-key-made-for-this-test"


@pytest.mark.parametrize(
    "key",
    [Key(Secret(VALUE), "2026"), Key(Secret.named("STRIPE", VALUE)), PrivateKey(Secret(VALUE), "kid")],
    ids=["shared", "named", "private"],
)
def test_a_key_is_shown_as_its_redaction(key: Key | PrivateKey) -> None:
    for shown in (str(key), repr(key), f"{key}", f"{[key]}", f"{key!r:>60}"):
        assert VALUE not in shown
        assert "[REDACTED" in shown
    with pytest.raises(TypeError):
        pickle.dumps(key)


def test_a_key_that_is_no_text_signs_with_its_own_bytes() -> None:
    raw = bytes(range(256))
    key = Key(Secret(raw))
    at = datetime(2026, 12, 14, 13, tzinfo=UTC)
    headers = sign(body=b"{}", key=key, at=at, vendor="github")
    assert f"sha256={hmac.new(raw, b'{}', hashlib.sha256).hexdigest()}" in [value for _, value in headers]
    verify(body=b"{}", headers=headers, keys=[key], clock=lambda: at, vendor="github")


def test_a_key_keeps_its_id() -> None:
    assert Key(Secret(VALUE), "2026").id == "2026"
    assert PrivateKey(Secret(VALUE)).id is None


@pytest.mark.parametrize(
    "name", ["party", "nonce", "access_token", "code", "require_hashes", "max_age", "lifetime", "claims"]
)
def test_a_rule_that_is_none_is_no_rule_left_out(name: str) -> None:
    stated: dict[str, Any] = {name: None}
    with pytest.raises(TypeError, match=f"{name} is None"):
        IdTokenRules(issuers=["https://issuer.example"], audiences=["app"], **stated)


def test_the_rules_of_an_id_token_show_no_credential_issued_with_it() -> None:
    rules = IdTokenRules(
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


AT = "2026-12-14T13:00:00Z"
RULES = IdTokenRules(issuers=["https://issuer.example"], audiences=["app"], access_token=Secret(VALUE))


@pytest.mark.parametrize(
    "call",
    [
        lambda: verify(body=b"{}", headers=[], keys=[Key(Secret(VALUE))], clock=lambda: AT, vendor="stripe"),
        lambda: sign(body=b"{}", key=PrivateKey(Secret(VALUE)), at=AT, vendor="stripe"),
        lambda: check_id_token(Secret(VALUE), jwks={"keys": []}, rules=RULES, clock=lambda: AT),
        lambda: screen_id_token(Secret(VALUE), rules=RULES, clock=lambda: AT),
    ],
    ids=["verify", "sign", "check_id_token", "screen_id_token"],
)
def test_no_traceback_of_a_refusal_shows_a_credential(call: Callable[[], object]) -> None:
    shown = raising(call)
    assert "lunarlight/webhook/__init__.py" in shown
    assert VALUE not in shown


def test_a_token_with_half_of_a_character_is_refused_and_not_shown() -> None:
    # Python's own error of such a text carries all of it.
    token = f"{VALUE}\udcff"
    headers = [("Authorization", f"Bearer {token}")]
    with pytest.raises(Refused) as screened:
        screen_id_token(token, rules=RULES, clock=lambda: AT)
    with pytest.raises(Refused) as pushed:
        verify_token(headers=headers, jwks={"keys": []}, audience="app", email="a@app.example", clock=lambda: AT)
    for refused in (screened, pushed):
        assert VALUE not in repr(refused.value)
