"""What no vector asks of a token: whom it is about, its claims, until when
it is accepted, what the screen names, what it is shown as, and the
host's clock where none is handed."""

from __future__ import annotations

import json
from datetime import UTC, datetime, timedelta
from typing import Any

import pytest

from lunarlight.openid import IdToken, Reason, Refused, Rules, Screened, check, screen
from lunarlight_testing import read, vector, without_seams

ISSUER = "https://token.actions.example"
AT = datetime(2027, 1, 15, 8, tzinfo=UTC)


def given(name: str) -> dict[str, Any]:
    """The input of the vector of ``check/`` named ``name``."""
    for case, text in read("openid"):
        if case == f"check/{name}":
            found, _ = vector(without_seams(text), "openid", case)
            held: dict[str, Any] = found
            return held
    raise AssertionError(f"no vector is named {name}")


def rules(input: dict[str, Any]) -> Rules:
    stated = {name: input[name] for name in ("issuers", "audiences", "profile", "leeway") if name in input}
    return Rules(**stated)


def checked(name: str) -> IdToken:
    input = given(name)
    return check(input["token"], jwks=input["jwks"], rules=rules(input), clock=lambda: AT)


def test_a_token_says_what_it_is_and_until_when_it_is_accepted() -> None:
    token = checked("accepted")
    assert token.issuer == ISSUER
    assert token.subject == "repo:org/plugin:ref:refs/heads/main"
    assert token.id == "openid:68a985c3cb3ca2a142ea3a724c797251ff27b6da2a383fce3fb8e57ec95b64c6"
    assert token.until == AT + timedelta(minutes=6)
    assert token.claim("repository") == "org/plugin"
    assert token.claim("repository_id") == "42"
    assert token.claim("ref_protected") == "true"
    assert token.claim("nonce") is None
    assert repr(token) == f"IdToken(issuer={ISSUER!r}, subject='repo:org/plugin:ref:refs/heads/main')"
    with pytest.raises(TypeError):
        IdToken()


def test_a_token_that_expires_past_the_last_instant_is_accepted_until_then() -> None:
    assert checked("expires-past-the-year-9999").until.year == 9999


def test_a_bearer_token_may_name_no_subject() -> None:
    assert checked("jwt-without-a-subject-or-an-issue").subject is None


def test_the_screen_names_the_issuer_and_the_key() -> None:
    for name, key in (("accepted", "rsa-one"), ("accepted-without-a-key-id", None)):
        input = given(name)
        assert screen(input["token"], rules=rules(input), clock=lambda: AT) == Screened(ISSUER, key), name


def test_keys_are_taken_as_an_object_and_as_its_text() -> None:
    input = given("accepted")
    written = json.dumps(input["jwks"])
    for keys in (written, written.encode()):
        assert check(input["token"], jwks=keys, rules=rules(input), clock=lambda: AT).id == checked("accepted").id


def test_keys_that_are_none_are_unusable() -> None:
    input = given("accepted")
    held = rules(input)
    with pytest.raises(Refused) as refused:
        check(input["token"], jwks=None, rules=held, clock=lambda: AT)
    assert refused.value.reason is Reason.UNUSABLE_KEY
    assert refused.value.what is None
    assert refused.value.timing is None


def test_a_refusal_names_what_it_is_about() -> None:
    input = given("accepted")
    held = Rules(issuers=input["issuers"], audiences=input["audiences"], claims={"repository": "other/*"})
    with pytest.raises(Refused) as refused:
        check(input["token"], jwks=input["jwks"], rules=held, clock=lambda: AT)
    assert refused.value.kind == "wrong_claim"
    assert refused.value.what == "repository"


def test_the_hosts_clock_is_read_where_none_is_handed() -> None:
    input = given("accepted")
    held = rules(input)
    with pytest.raises(Refused) as refused:
        check(input["token"], jwks=input["jwks"], rules=held)
    assert refused.value.reason is Reason.OUTSIDE_TOLERANCE
    assert refused.value.timing is not None
