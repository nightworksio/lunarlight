"""Every vector of ``vectors/webauthn/`` the bridge carries, answered
through this package as the bridge's own runner answers it. The cases of
Apple's App Attest, Android's key attestation, and the metadata and models
they are read from, are passed over: they are not carried."""

from __future__ import annotations

import base64
import json
from datetime import UTC, datetime
from typing import Any

from lunarlight.webauthn import RelyingParty, User, WebauthnError, ceremony, record
from lunarlight_testing import answer_every, files, vector

PASSED_OVER = ("android-attest/", "app-attest/", "metadata/", "models/")
"""The parts of the vectors that are not carried."""


def at(seconds: int) -> datetime:
    """The instant of ``seconds`` since 1970, as a vector writes ``now``."""
    return datetime.fromtimestamp(seconds, UTC)


def unbase64url(text: str) -> bytes:
    """The bytes the base64url ``text`` writes, without its padding."""
    return base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))


def hexed(extensions: bytes | None) -> str | None:
    """An authenticator's extensions in hex, as the vectors write them."""
    return None if extensions is None else extensions.hex()


def answered(case: str, given: dict[str, Any]) -> Any:
    """What this package answers ``given``, or raises."""
    kind = case.split("/")[0]
    if kind == "record":
        return record(given["record"])
    if kind == "ceremony":
        return ceremony(given["ceremony"])
    party = RelyingParty(given["configuration"])
    if kind == "configuration":
        return True
    if kind == "registration-options":
        person = given["user"]
        user = User(unbase64url(person["id"]), person["name"], person["display_name"])
        begun = party.begin_registration(user, at(given["now"]), bytes.fromhex(given["drawn"]), given["excluded"])
        return {"options": json.loads(begun.options), "ceremony": begun.ceremony}
    if kind == "authentication-options":
        begun = party.begin_authentication(at(given["now"]), bytes.fromhex(given["drawn"]), given["allowed"])
        return {"options": json.loads(begun.options), "ceremony": begun.ceremony}
    if kind == "registration":
        registered = party.finish_registration(given["ceremony"], given["response"], at(given["now"]))
        return {**registered._asdict(), "extensions": hexed(registered.extensions)}
    assert kind == "authentication", f"{case}: no such kind of case"
    signed_in = party.finish_authentication(given["ceremony"], given["response"], given["record"], at(given["now"]))
    return {**signed_in._asdict(), "extensions": hexed(signed_in.extensions)}


def answer(case: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, in the shape of its
    ``expect``."""
    try:
        return {"ok": answered(case, given)}
    except WebauthnError as refused:
        return {"error": refused.kind}


def test_every_passkey_vector_is_answered_as_it_expects() -> None:
    every = dict(files("webauthn"))
    cases = [
        name.removesuffix(".json") for name in every if name.endswith(".json") and not name.startswith(PASSED_OVER)
    ]

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(every[f"{case}.json"].decode(), "webauthn", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 100
