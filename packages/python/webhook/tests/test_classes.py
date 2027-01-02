"""What the classes are beside the vectors: each made by its factories alone,
and an issuer's keys taken as it publishes them, in each form they come in."""

from __future__ import annotations

import json
from collections.abc import Callable, Mapping
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import (
    Key,
    Reason,
    Refused,
    Scheme,
    Verified,
    bot_framework_endorsement,
    check_jwks,
    verify,
    verify_token,
)
from lunarlight_native import _native

AT = datetime(2027, 1, 15, 8, tzinfo=UTC)
NONE: Mapping[str, Any] = {"keys": []}


@pytest.mark.parametrize("made", [Scheme, Verified])
def test_each_is_made_by_the_package_alone(made: Callable[[], object]) -> None:
    with pytest.raises(TypeError, match=r"(made with|by verify)"):
        made()


@pytest.mark.parametrize("jwks", [NONE, json.dumps(NONE), json.dumps(NONE).encode()])
def test_keys_are_read_as_an_object_a_text_and_bytes(jwks: Mapping[str, Any] | str | bytes) -> None:
    check_jwks(jwks)
    assert bot_framework_endorsement(jwks, "msteams").endorsed == ()
    with pytest.raises(Refused) as refused:
        verify_token(headers=[], jwks=jwks, audience="a", email="b", issuers=["https://issuer.example"])
    assert refused.value.reason is Reason.MISSING


def test_keys_that_are_no_set_are_unusable() -> None:
    with pytest.raises(Refused) as refused:
        check_jwks("[]")
    assert refused.value.reason is Reason.UNUSABLE_KEY


def test_a_build_without_the_framework_s_check_says_so(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delattr(_native, "webhook_bot_framework_endorsement")
    with pytest.raises(NotImplementedError, match="carries no webhook_bot_framework_endorsement"):
        bot_framework_endorsement(NONE, "msteams")


@pytest.mark.parametrize(
    ("headers", "kind", "what"),
    [([], "missing", "x-gitlab-token"), ([("X-Gitlab-Token", "another")], "wrong_signature", None)],
)
def test_a_refusal_names_the_header_it_is_about_or_none(
    headers: list[tuple[str, str]], kind: str, what: str | None
) -> None:
    keys = [Key(Secret("a-token-made-for-this-test"))]
    with pytest.raises(Refused) as refused:
        verify(body=b"{}", headers=headers, keys=keys, clock=lambda: AT, vendor="gitlab_token")
    assert (refused.value.kind, refused.value.what) == (kind, what)
