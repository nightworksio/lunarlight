"""Nothing prints a key: a Key and a PrivateKey are shown as the secret they
were made from, and are not pickled."""

from __future__ import annotations

import pickle

import pytest

from lunarlight.secret import Secret
from lunarlight.webhook import Key, PrivateKey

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


def test_a_key_keeps_its_id() -> None:
    assert Key(Secret(VALUE), "2026").id == "2026"
    assert PrivateKey(Secret(VALUE)).id is None
