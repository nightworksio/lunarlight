"""A delivery whose handling failed is released: the store forgets it, and
its sender's next attempt is accepted. One that names no id asks nothing,
and a store that fails to forget refuses as ``unkept``, from what it
raised."""

from __future__ import annotations

import base64
from datetime import UTC, datetime

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import Key, Refused, Verified, sign, verify

# Standard Webhooks' prefix before a key made up for these tests, which
# reads as what it is.
KEY = Key(Secret("whsec_" + base64.b64encode(b"not a real key, made for these tests").decode()))
AT = datetime(2027, 1, 15, 8, tzinfo=UTC)
BODY = b'{"event":"order.paid"}'


class Store:
    """A store of the deliveries that were accepted, which counts what it is
    asked."""

    def __init__(self) -> None:
        self.held: set[str] = set()
        self.released: list[str] = []

    def insert(self, id: str, until: datetime) -> bool:
        if id in self.held:
            return False
        self.held.add(id)
        return True

    def release(self, id: str) -> None:
        self.released.append(id)
        self.held.discard(id)


class Failing(Store):
    """A store that cannot forget."""

    def release(self, id: str) -> None:
        raise OSError("the store is not reachable")


def delivered(id: str | None) -> Verified:
    headers = sign(body=BODY, key=KEY, at=AT, vendor="standard_webhooks", id=id)
    return verify(body=BODY, headers=headers, keys=[KEY], clock=lambda: AT, vendor="standard_webhooks")


def test_a_released_delivery_is_accepted_again() -> None:
    store = Store()
    verified = delivered("msg_1")
    verified.once(store, AT)
    with pytest.raises(Refused) as replayed:
        verified.once(store, AT)
    assert replayed.value.kind == "replayed"
    verified.release(store)
    assert store.released == [verified.id]
    assert verified.once(store, AT).id == verified.id


def test_a_delivery_never_remembered_is_released_all_the_same() -> None:
    store = Store()
    verified = delivered("msg_2")
    verified.release(store)
    assert verified.id is not None
    assert verified.id.endswith("msg_2")
    assert store.released == [verified.id]


def test_a_store_that_fails_to_forget_refuses_as_unkept() -> None:
    verified = delivered("msg_3")
    store = Failing()
    with pytest.raises(Refused) as refused:
        verified.release(store)
    assert refused.value.kind == "unkept"
    assert isinstance(refused.value.__cause__, OSError)


def test_a_delivery_that_names_no_id_asks_the_store_nothing() -> None:
    token = "a-token-made-for-this-test"
    headers = [("X-Gitlab-Token", token)]
    verified = verify(body=BODY, headers=headers, keys=[Key(Secret(token))], clock=lambda: AT, vendor="gitlab_token")
    assert verified.id is None
    store = Failing()
    verified.release(store)
    assert store.released == []
