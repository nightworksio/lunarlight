"""What a token proved is a delivery under the scheme ``openid``, presented,
whose id and until are the token's, which ``once`` takes once."""

from __future__ import annotations

from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.openid import Rules, check
from lunarlight.webhook import Refused, Verified
from lunarlight_testing import read, vector, without_seams

AT = datetime(2027, 1, 15, 8, tzinfo=UTC)


class Store:
    """A store of the deliveries that were accepted, and until when."""

    def __init__(self) -> None:
        self.held: dict[str, datetime] = {}

    def insert(self, id: str, until: datetime) -> bool:
        if id in self.held:
            return False
        self.held[id] = until
        return True

    def release(self, id: str) -> None:
        self.held.pop(id, None)


def accepted() -> dict[str, Any]:
    for case, text in read("openid"):
        if case == "check/accepted":
            given, _ = vector(without_seams(text), "openid", case)
            held: dict[str, Any] = given
            return held
    raise AssertionError("no vector is named accepted")


def test_a_token_proves_a_delivery_of_its_id_and_its_until() -> None:
    given = accepted()
    token = check(
        given["token"],
        jwks=given["jwks"],
        rules=Rules(issuers=given["issuers"], audiences=given["audiences"]),
        clock=lambda: AT,
    )
    verified = Verified.of_token(token)
    assert verified.scheme == "openid"
    assert verified.proof == "presented"
    assert verified.id == token.id
    assert verified.until == token.until
    assert verified.key is None
    assert verified.digest is None
    seen = Store()
    verified.once(seen, AT)
    assert seen.held == {token.id: token.until}
    again = Verified.of_token(token)
    with pytest.raises(Refused) as replayed:
        again.once(seen, AT)
    assert replayed.value.kind == "replayed"
