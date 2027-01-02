"""Nothing prints a key: a Key and a PrivateKey are shown as the secret they
were made from, and are not pickled, and no refusal shows a credential."""

from __future__ import annotations

import pickle
from collections.abc import Callable
from datetime import UTC, datetime

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import Key, PrivateKey, Refused, check_bot_framework, sign, verify, verify_token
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


def test_a_key_that_is_no_text_is_refused_and_not_shown() -> None:
    # A vendor hands its key over as a text, which the engine reads.
    key = Key(Secret(VALUE.encode() + b"\xff"))
    calls: list[Callable[[], object]] = [
        lambda: sign(body=b"{}", key=key, at=AT, vendor="github"),
        lambda: verify(body=b"{}", headers=[], keys=[key], clock=lambda: AT, vendor="github"),
    ]
    for call in calls:
        with pytest.raises(ValueError, match=r"^a secret held in a text is not UTF-8$"):
            call()
        assert VALUE not in raising(call)


def test_a_key_keeps_its_id() -> None:
    assert Key(Secret(VALUE), "2026").id == "2026"
    assert PrivateKey(Secret(VALUE)).id is None


AT = datetime(2026, 12, 14, 13, tzinfo=UTC)
BEARER = [("Authorization", f"Bearer {VALUE}")]


@pytest.mark.parametrize(
    "call",
    [
        lambda: verify(body=b"{}", headers=[], keys=[Key(Secret(VALUE))], clock=lambda: AT, vendor="stripe"),
        lambda: sign(body=b"{}", key=PrivateKey(Secret(VALUE)), at=AT, vendor="stripe"),
        lambda: check_bot_framework(
            headers=BEARER,
            jwks={"keys": []},
            app_id="app",
            channel="msteams",
            clock=lambda: AT,
        ),
        lambda: verify_token(
            headers=BEARER,
            jwks={"keys": []},
            audience="app",
            email="a@app.example",
            clock=lambda: AT,
        ),
        # Which header carries a credential is the scheme's to say.
        lambda: verify(
            body=b"{}",
            headers=[("X-Gitlab-Token", VALUE)],
            keys=[Key(Secret("another-key"))],
            clock=lambda: AT,
            vendor="gitlab_token",
        ),
    ],
    ids=["verify", "sign", "check_bot_framework", "verify_token", "presented"],
)
def test_no_traceback_of_a_refusal_shows_a_credential(call: Callable[[], object]) -> None:
    shown = raising(call)
    assert "lunarlight/webhook/__init__.py" in shown
    assert VALUE not in shown


def test_no_traceback_of_a_clock_that_raises_shows_a_credential() -> None:
    def stopped() -> datetime:
        raise OSError("the clock is not reachable")

    calls: list[Callable[[], object]] = [
        lambda: verify(body=b"{}", headers=BEARER, keys=[], clock=stopped, vendor="github"),
        lambda: verify_token(headers=BEARER, jwks={}, audience="app", email="a@app.example", clock=stopped),
        lambda: check_bot_framework(headers=BEARER, jwks={}, app_id="app", channel="msteams", clock=stopped),
    ]
    for call in calls:
        shown = raising(call)
        assert "the clock is not reachable" in shown
        assert VALUE not in shown


def test_a_token_with_half_of_a_character_is_refused_and_not_shown() -> None:
    # Python's own error of such a text carries all of it.
    token = f"{VALUE}\udcff"
    headers = [("Authorization", f"Bearer {token}")]
    with pytest.raises(Refused) as framed:
        check_bot_framework(headers=headers, jwks={"keys": []}, app_id="app", channel="msteams", clock=lambda: AT)
    with pytest.raises(Refused) as pushed:
        verify_token(headers=headers, jwks={"keys": []}, audience="app", email="a@app.example", clock=lambda: AT)
    for refused in (framed, pushed):
        assert VALUE not in repr(refused.value)
