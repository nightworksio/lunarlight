"""Nothing prints a secret: every way Python shows a value shows the
redaction of a Secret, a SecretText, an address's Login and a class that
holds a secret, and the value leaves only through expose."""

from __future__ import annotations

import copy
import json
import logging
import pickle
import pprint
from collections.abc import Callable
from datetime import UTC, datetime, timedelta, timezone
from functools import partial
from typing import Any

import pytest

from lunarlight.secret import (
    REDACTED,
    REDACTED_PREFIX,
    STAND_IN,
    Bound,
    BoundError,
    HoldsSecret,
    Lent,
    Login,
    Secret,
    SecretText,
    Withholder,
    instant,
    login,
    redaction,
    without_secrets,
)
from lunarlight.secret._secret import _Redacted
from lunarlight_native import Fault
from lunarlight_testing import Offsetless, raising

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


def test_no_way_pickle_asks_for_a_secret_answers() -> None:
    for asked in (object.__reduce__, object.__reduce_ex__, object.__getstate__):
        name = asked.__name__
        with pytest.raises(TypeError, match="a Secret is not pickled"):
            getattr(Secret(VALUE), name)(*([4] if name == "__reduce_ex__" else []))


def test_what_says_no_redaction_of_its_own_is_shown_as_nothing() -> None:
    class Silent(_Redacted):
        __slots__ = ()

    with pytest.raises(NotImplementedError):
        str(Silent())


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
    with pytest.raises(AttributeError):
        del address._rest
    with pytest.raises(TypeError):
        extend(Login)

    text = SecretText(["Bearer ", secret])
    with pytest.raises(AttributeError):
        text._segments = ()
    with pytest.raises(AttributeError):
        del text._segments
    with pytest.raises(TypeError):
        extend(SecretText)

    key = Key(secret)
    with pytest.raises(AttributeError, match="a Key is not changed"):
        key.other = "x"
    with pytest.raises(AttributeError, match="a Key is not changed"):
        del key.other  # type: ignore[attr-defined]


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


def test_a_secret_under_another_name_keeps_all_else() -> None:
    held = Secret.named("OLD", VALUE).with_expires(UNTIL).only_to(["api.example"])
    renamed = held.with_name("NEW")
    assert (renamed.name, renamed.expose(), renamed.expires, renamed.bound) == ("NEW", VALUE, UNTIL, held.bound)
    assert str(renamed) == "[REDACTED:NEW]"
    assert held.name == "OLD"
    assert renamed.same_as(Secret.named("NEW", VALUE).with_expires(UNTIL).only_to(["api.example"]))
    with pytest.raises(TypeError, match=r"^a secret's name is a str$"):
        held.with_name(None)  # type: ignore[arg-type]


def test_two_secrets_are_the_same_by_name_and_value() -> None:
    one, other = Secret(VALUE), Secret(VALUE)
    assert one.same_as(other)
    assert one != other
    assert not one.same_as(Secret(VALUE + "x"))
    assert not Secret(VALUE, "A").same_as(Secret(VALUE, "B"))


def test_a_secret_matches_its_value_and_nothing_else_whatever_its_name_or_expiry() -> None:
    secret = Secret.named("TOKEN", "hunter2").with_expires(UNTIL)
    assert secret.matches("hunter2")
    assert secret.matches(b"hunter2")
    for presented in ("hunter", "hunter22", "hunter2hunter2", "Hunter2", "", b"hunter"):
        assert not secret.matches(presented), presented
    assert Secret("").matches(b"")
    assert Secret("Zoë").matches("Zoë".encode())


def test_a_redaction_by_a_name_is_what_a_secret_of_that_name_shows() -> None:
    assert redaction("STRIPE") == Secret.named("STRIPE", VALUE).redacted()
    assert redaction(None) == REDACTED
    for shown_one in (redaction("STRIPE"), redaction(""), REDACTED):
        assert shown_one.startswith(REDACTED_PREFIX)


UNTIL = datetime(2026, 12, 14, 13, tzinfo=UTC)


def test_a_secret_expires_at_its_instant_and_from_then_on() -> None:
    minted = Secret.named("TOKEN", VALUE).with_expires(UNTIL)
    assert minted.expires == UNTIL
    assert not minted.expired_at(UNTIL - timedelta(microseconds=1))
    assert minted.expired_at(UNTIL)
    assert minted.expired_at(UNTIL.astimezone(timezone(timedelta(hours=1))))
    assert minted.expired_at(UNTIL + timedelta(seconds=1))
    unlimited = Secret.named("TOKEN", VALUE)
    assert unlimited.expires is None
    assert not unlimited.expired_at(datetime.max.replace(tzinfo=UTC))


def test_an_expiry_shows_nothing_more_and_keeps_the_name_and_the_value() -> None:
    minted = Secret.named("TOKEN", VALUE).with_expires(UNTIL)
    assert (minted.name, minted.expose(), str(minted), repr(minted)) == (
        "TOKEN",
        VALUE,
        "[REDACTED:TOKEN]",
        "[REDACTED:TOKEN]",
    )
    with pytest.raises(AttributeError):
        minted._expires = None


def test_secrets_are_the_same_by_their_expiry_too() -> None:
    minted = Secret.named("TOKEN", VALUE).with_expires(UNTIL)
    assert minted.same_as(Secret.named("TOKEN", VALUE).with_expires(UNTIL))
    assert not minted.same_as(Secret.named("TOKEN", VALUE))
    assert not Secret.named("TOKEN", VALUE).same_as(minted)
    assert not minted.same_as(Secret.named("TOKEN", VALUE).with_expires(UNTIL + timedelta(seconds=1)))


def test_a_moment_with_an_offset_is_an_instant_and_one_without_is_none() -> None:
    for moment in (UNTIL, datetime(2026, 12, 14, 13, tzinfo=timezone(timedelta(hours=-5)))):
        assert instant(moment) is moment
    for naive in (datetime(2026, 12, 14, 13), datetime(2026, 12, 14, 13, tzinfo=Offsetless())):
        with pytest.raises(ValueError, match="no instant"):
            instant(naive)
    with pytest.raises(TypeError):
        instant("2026-12-14T13:00:00Z")  # type: ignore[arg-type]


def test_a_moment_without_a_time_zone_is_no_instant() -> None:
    secret = Secret(VALUE)
    for naive in (datetime(2026, 12, 14, 13), datetime(2026, 12, 14, 13, tzinfo=Offsetless())):
        with pytest.raises(ValueError, match="no instant"):
            secret.with_expires(naive)
        with pytest.raises(ValueError, match="no instant"):
            secret.expired_at(naive)
    with pytest.raises(TypeError):
        secret.with_expires("2026-12-14T13:00:00Z")  # type: ignore[arg-type]


def test_what_is_made_of_wrong_parts_is_refused() -> None:
    with pytest.raises(TypeError, match=r"^a secret's value is a str or bytes$"):
        Secret(bytearray(b"bytes"))  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        Secret(1)  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        Secret("a", 1)  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        SecretText([1])  # type: ignore[list-item]
    with pytest.raises(TypeError):
        Key("not a secret")  # type: ignore[arg-type]


@pytest.mark.parametrize(
    "value",
    [
        b"\xff".decode("utf-8", "surrogateescape") + VALUE,
        VALUE + "\ud83d",
        "\ud83d\ude00" + VALUE,
    ],
)
def test_a_value_that_is_no_text_in_utf_8_is_refused_and_not_shown(value: str) -> None:
    # Python's own error, raised as such a value is handed to an engine,
    # holds the whole of it.
    with pytest.raises(UnicodeEncodeError) as python:
        value.encode()
    assert VALUE in repr(python.value)
    makes: list[Callable[[], Secret]] = [lambda: Secret(value), lambda: Secret(VALUE).derived(value)]
    for made in makes:
        with pytest.raises(ValueError, match=r"^a secret's value holds half of a character") as refused:
            made()
        assert type(refused.value) is ValueError
        assert VALUE not in repr(refused.value)
        assert refused.value.__context__ is None
    assert Secret("\U0001f600" + VALUE).expose() == "\U0001f600" + VALUE
    # A reporter shows the locals of each frame the refusal went through.
    assert VALUE not in raising(partial(Secret, value))


def test_a_value_that_is_neither_str_nor_bytes_is_refused_and_not_shown() -> None:
    no_value: Any = bytearray(VALUE.encode())
    no_name: Any = 1
    for refused in (partial(Secret, no_value), partial(Secret, VALUE, name=no_name)):
        shown = raising(refused)
        assert "TypeError" in shown
        assert VALUE not in shown


def test_half_of_a_character_beside_a_secret_raises_nothing() -> None:
    # Each is handed over by a stranger, or is a line of a log, and Python's
    # own error of it would carry it.
    half = "\udcff"
    held = Secret(VALUE)
    assert not held.matches(VALUE + half)
    address = f"https://user{half}:{VALUE}@api.example/{half}"
    assert Withholder().without_credentials(address) == f"https://{REDACTED}@api.example/{half}"
    found = login(address)
    assert found is not None
    assert found.expose_login() == f"user\ufffd:{VALUE}"
    assert held.only_to(["api.example"]).misdirected(f"api{half}.example", True) is not None
    with pytest.raises(BoundError) as refused:
        Bound([f"https://user:{VALUE}@api{half}.example"])
    assert VALUE not in repr(refused.value)


RAW = bytes(range(256))
"""A key that is no text: every byte there is, and most of them no UTF-8."""


def test_a_secret_holds_bytes_that_are_no_text() -> None:
    raw = Secret.named("SIGNING_KEY", RAW)
    assert raw.expose_bytes() == RAW
    with pytest.raises(ValueError, match=r"^a secret's value is no text in UTF-8: expose_bytes\(\) answers it$") as no:
        raw.expose()
    assert no.value.__context__ is None
    assert set(shown(raw)[:3]) == {"[REDACTED:SIGNING_KEY]"}
    assert raw.matches(RAW)
    assert not raw.matches(RAW[:-1])
    assert raw.same_as(Secret.named("SIGNING_KEY", RAW))
    assert not raw.same_as(Secret.named("SIGNING_KEY", RAW[:-1]))
    derived = raw.derived(RAW[:3])
    assert (derived.name, derived.expose_bytes()) == ("SIGNING_KEY", RAW[:3])
    assert raw.with_expires(UNTIL).expose_bytes() == RAW
    assert raw.only_to(["api.example"]).expose_bytes() == RAW
    bearer = SecretText(["Bearer ", raw])
    with pytest.raises(ValueError, match="expose_bytes"):
        bearer.expose()
    # No text holds it, so a text is left as it is.
    assert without_secrets("a line", [raw], Secret.redacted) == "a line"


def test_bytes_that_are_text_are_the_text_and_a_text_is_its_utf_8() -> None:
    held = Secret("Zoë".encode())
    assert held.expose() == "Zoë"
    assert held.same_as(Secret("Zoë"))
    assert Secret("Zoë").expose_bytes() == "Zoë".encode()
    assert Secret.of(b"").expose() == ""
    assert without_secrets("for Zoë", [held], lambda _: "*") == "for *"

    class Raw(bytes):
        """Bytes of a class of their own, which a secret does not keep."""

    assert type(Secret(Raw(b"key")).expose_bytes()) is bytes


def test_secrets_are_taken_out_of_a_text_the_longest_first() -> None:
    short = Secret("abc", "SHORT")
    long = Secret("abcdef", "LONG")
    said = "x abcdef y abc z"
    assert without_secrets(said, [short, long], Secret.redacted) == "x [REDACTED:LONG] y [REDACTED:SHORT] z"
    assert without_secrets(said, [Secret("")], Secret.redacted) == said
    assert redaction(None) == REDACTED


def test_overlapping_secrets_are_taken_out_as_one_run() -> None:
    asked: list[Secret] = []

    def stand_in(secret: Secret) -> str:
        asked.append(secret)
        return "#"

    assert without_secrets("<abc>", [Secret("ab"), Secret("bc")], stand_in) == "<#>"
    assert len(asked) == 1
    assert without_secrets("aaa", [Secret("aa")], lambda _: "#") == "#"
    first, middle, short = Secret("abc", "FIRST"), Secret("cde", "MIDDLE"), Secret("ef", "SHORT")
    assert without_secrets("abcdefg", [short, middle, first], Secret.redacted) == "[REDACTED:MIDDLE]g"
    held, long = Secret("cd", "HELD"), Secret("abcdef", "LONG")
    assert without_secrets("abcdef!", [held, long], Secret.redacted) == "[REDACTED:LONG]!"
    accented, plain = Secret("é1", "ACCENTED"), Secret("1x", "PLAIN")
    assert without_secrets("é1x!", [plain, accented], Secret.redacted) == "[REDACTED:ACCENTED]!"
    one, other = Secret("ab", "ONE"), Secret("cd", "OTHER")
    assert without_secrets("abcd", [one, other], Secret.redacted) == "[REDACTED:ONE][REDACTED:OTHER]"
    assert without_secrets("abcdef E", [long, Secret("E")], Secret.redacted) == "[REDACTED:LONG] [REDACTED]"
    assert without_secrets("abx", [Secret("ab"), Secret("#x")], lambda _: "#") == "#x"


def test_a_stand_in_holds_a_value_that_is_no_credential_and_shows_its_name() -> None:
    stand_in = Secret.stand_in("FORGE_TOKEN")
    assert stand_in.same_as(Secret.named("FORGE_TOKEN", STAND_IN))
    assert stand_in.expose() == STAND_IN
    assert str(stand_in) == "[REDACTED:FORGE_TOKEN]"
    assert STAND_IN.isascii()
    assert STAND_IN.isprintable()
    assert " " not in STAND_IN


def test_what_is_lent_is_named_by_its_place_and_its_value_leaves_only_through_expose() -> None:
    lent = Lent()
    assert lent.place(Secret.named("API_KEY", VALUE)) == 0
    assert lent.pieces(SecretText(["Bearer ", Secret("other"), "!"])) == [
        {"plain": "Bearer "},
        {"secret": 1},
        {"plain": "!"},
    ]
    assert lent.names() == ["API_KEY", None]
    assert lent.expose() == [VALUE.encode(), b"other"]
    assert lent.bounds() == [None, None]
    assert set(shown(lent)[:3]) == {"Lent(2)"}
    for showing in shown(lent):
        assert VALUE not in showing
    assert lent.place(Secret("a third")) == 2
    with pytest.raises(TypeError):
        pickle.dumps(lent)
    with pytest.raises(TypeError):
        lent.place(VALUE)  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        extend(Lent)


def test_a_text_an_engine_answers_holds_the_secrets_that_were_lent() -> None:
    lent = Lent()
    key = Secret.named("API_KEY", VALUE).only_to(["api.example"])
    lent.place(Secret("first"))
    lent.place(key)
    text = lent.text([{"plain": "wss://api.example/?token="}, {"secret": 1}])
    assert text.segments == ("wss://api.example/?token=", key)
    lent.place(key.bound_to(Bound([])))
    lent.place(Secret("last").bound_to(Bound(["b.example", "a.example"]).over_plain()))
    assert lent.bounds() == [
        None,
        (["api.example"], False),
        ([], False),
        (["a.example", "b.example"], True),
    ]
    assert lent.text("wss://api.example/").segments == ("wss://api.example/",)
    assert lent.text([{"secret": 0}]).expose() == "first"
    for place in (-1, 4, 5):
        with pytest.raises(Fault):
            lent.text([{"secret": place}])
