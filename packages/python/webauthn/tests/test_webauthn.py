"""What a relying party says beside the vectors: a configuration that cannot
hold is refused as it is read, and a ceremony begun shows what it was
read from."""

from __future__ import annotations

import json
from datetime import UTC, datetime

import pytest

from lunarlight.webauthn import RelyingParty, User, WebauthnError

CONFIGURATION = '{"id":"example.org","name":"Example","origins":["https://example.org"]}'
NOW = datetime(2027, 1, 15, 8, tzinfo=UTC)


def test_a_configuration_that_cannot_hold_is_refused_as_it_is_read() -> None:
    unheld = CONFIGURATION.replace("}", ',"algorithms":[-53]}')
    with pytest.raises(WebauthnError) as refused:
        RelyingParty(unheld)
    assert refused.value.kind == "algorithms"
    assert repr(RelyingParty(CONFIGURATION)) == f"RelyingParty({CONFIGURATION!r})"


def test_a_ceremony_begun_with_no_records_names_none() -> None:
    party = RelyingParty(CONFIGURATION)
    registering = json.loads(party.begin_registration(User(b"user", "ada", "Ada"), NOW, bytes(range(32))).options)
    signing_in = json.loads(party.begin_authentication(NOW, bytes(range(32))).options)
    assert registering.get("excludeCredentials", []) == []
    assert registering["user"]["id"] == "dXNlcg"
    assert signing_in["challenge"] == "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"
    assert signing_in.get("allowCredentials", []) == []


def test_a_moment_without_an_offset_is_no_instant() -> None:
    party, naive, random = RelyingParty(CONFIGURATION), datetime(2027, 1, 15), bytes(32)
    with pytest.raises(ValueError, match="time zone"):
        party.begin_authentication(naive, random)
