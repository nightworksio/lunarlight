"""Nothing prints a secret: every way Python shows a value shows the
redaction of a Secret, a SecretText, an address's Login and a class that
holds a secret, and the value leaves only through expose."""

from __future__ import annotations

import copy
import json
import logging
import pickle
import pprint
from typing import Any

import pytest

from lunarlight.secret import (
    REDACTED,
    HoldsSecret,
    Login,
    Secret,
    SecretText,
    redaction,
    without_secrets,
)

VALUE = "hunter2-sk-live-0123456789"


class Key(HoldsSecret):
    """A class of an application's own, made from a secret."""

    __slots__ = ()

    def expose_key(self) -> str:
        return self._expose_secret().expose()


def shown(value: Any) -> list[str]:
    """Every way Python shows ``value`` without being asked for its secret."""
    held = {"value": value}
    return [
        str(value),
        repr(value),
        format(value),
        format(value, ">40"),
        f"{value}",
        f"{value!r}",
        f"{value=}",
        "%s" % (value,),  # noqa: UP031 - the old printf form is a way of showing too
        "%r" % (value,),  # noqa: UP031
        "{}".format(value),  # noqa: UP032
        repr(held),
        str([value]),
        pprint.pformat(held),
        json.dumps(held, default=str),
    ]


def extend(base: type) -> type:
    """A class made from ``base`` only for the refusal of making it."""
    return type(f"Extended{base.__name__}", (base,), {})


def every() -> list[Any]:
    secret = Secret(VALUE)
    named = Secret.named("STRIPE", VALUE)
    return [
        secret,
        named,
        SecretText.of("Bearer ").and_secret(named).and_("!"),
        Key(named),
        Login("postgres", f"app:{VALUE}", "@db/app"),
    ]


@pytest.mark.parametrize("value", every(), ids=["secret", "named", "text", "holder", "login"])
def test_every_showing_is_the_redaction(value: Any) -> None:
    for one in shown(value):
        assert VALUE not in one, one
        assert "[REDACTED" in one, one


def test_a_log_record_shows_the_redaction(caplog: pytest.LogCaptureFixture) -> None:
    caplog.set_level(logging.INFO)
    for value in every():
        logging.getLogger("secrets").info("sent %s with %r", value, value)
    assert VALUE not in caplog.text
    assert caplog.text.count("[REDACTED") == 2 * len(every())


def test_a_secret_is_not_json() -> None:
    for value in every():
        with pytest.raises(TypeError):
            json.dumps(value)


def test_a_secret_is_not_pickled() -> None:
    for value in every():
        for protocol in range(pickle.HIGHEST_PROTOCOL + 1):
            with pytest.raises(TypeError, match="is not pickled"):
                pickle.dumps(value, protocol)


def test_a_copy_is_the_secret_itself() -> None:
    for value in every():
        assert copy.copy(value) is value
        assert copy.deepcopy(value) is value


def test_the_value_is_held_where_attributes_do_not_reach() -> None:
    for value in (Secret(VALUE), Login("postgres", f"app:{VALUE}", "@db/app")):
        for name in dir(value):
            assert VALUE not in repr(getattr(value, name, None)), name
        assert not hasattr(value, "__dict__")


def test_a_secret_is_not_changed_nor_extended() -> None:
    secret = Secret(VALUE)
    with pytest.raises(AttributeError):
        secret._name = "x"
    with pytest.raises(AttributeError):
        del secret._name
    with pytest.raises(TypeError):
        extend(Secret)

    address = Login("postgres", f"app:{VALUE}", "@db/app")
    with pytest.raises(AttributeError):
        address._rest = "x"
    with pytest.raises(TypeError):
        extend(Login)


def test_the_value_leaves_through_expose() -> None:
    named = Secret.named("STRIPE", VALUE)
    assert named.expose() == VALUE
    assert named.name == "STRIPE"
    assert named.redacted() == "[REDACTED:STRIPE]"
    assert Secret.of(VALUE).redacted() == REDACTED
    text = SecretText.of("Bearer ").and_secret(named)
    assert text.expose() == f"Bearer {VALUE}"
    assert text.redacted() == "Bearer [REDACTED:STRIPE]"
    assert text.redacted_with(lambda _: "***") == "Bearer ***"
    assert text.secrets() == [named]
    assert text.holds_secret()
    assert not SecretText.of("plain").holds_secret()
    assert SecretText.of(text) is text
    assert Key(named).expose_key() == VALUE
    assert Key(named).name() == "STRIPE"
    address = Login("postgres", f"app:{VALUE}", "@db/app")
    assert (address.scheme, address.expose_login(), address.rest) == ("postgres", f"app:{VALUE}", "@db/app")
    assert address.redacted() == "postgres://[REDACTED]@db/app"


def test_two_secrets_are_the_same_by_name_and_value() -> None:
    assert Secret(VALUE).same_as(Secret(VALUE))
    assert not Secret(VALUE).same_as(Secret(VALUE + "x"))
    assert not Secret(VALUE, "A").same_as(Secret(VALUE, "B"))
    assert Secret(VALUE) != Secret(VALUE)


def test_what_is_made_of_wrong_parts_is_refused() -> None:
    with pytest.raises(TypeError):
        Secret(b"bytes")  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        Secret("a", 1)  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        SecretText([1])  # type: ignore[list-item]
    with pytest.raises(TypeError):
        Key("not a secret")  # type: ignore[arg-type]


def test_secrets_are_taken_out_of_a_text_the_longest_first() -> None:
    short = Secret("abc", "SHORT")
    long = Secret("abcdef", "LONG")
    said = "x abcdef y abc z"
    assert without_secrets(said, [short, long], Secret.redacted) == "x [REDACTED:LONG] y [REDACTED:SHORT] z"
    assert without_secrets(said, [Secret("")], Secret.redacted) == said
    assert redaction(None) == REDACTED
