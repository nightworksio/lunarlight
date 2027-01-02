"""A secret bound to the hosts it may be sent to: the list is read as every
language reads it, a request to any other host or in the clear is refused
by a refusal that names the secret and the host, and nothing shows the
value."""

from __future__ import annotations

import pickle
import pprint
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.secret import (
    Bound,
    BoundError,
    Carried,
    HostFault,
    Misdirected,
    MisdirectedKind,
    Secret,
    SecretText,
)

VALUE = "not-a-real-key-0123456789"

LOGIN = "https://user:hunter2@api.example"
"""An entry that is a URL with a login, which no refusal quotes."""


def key() -> Secret:
    return Secret.named("API_KEY", VALUE).only_to(["api.example"])


def refusal(found: Misdirected | None) -> Misdirected:
    assert found is not None
    return found


@pytest.mark.parametrize("kind", list(MisdirectedKind))
def test_a_refusal_is_read_as_the_engine_writes_one(kind: MisdirectedKind) -> None:
    read = Misdirected.read({"reason": kind.value, "secret": "API_KEY", "host": "evil.example"})
    assert read == Misdirected(kind, "API_KEY", "evil.example")


def test_a_list_of_hosts_is_read_each_once_names_before_addresses() -> None:
    bound = Bound(["cdn.example.", "203.0.113.10", "API.example", "api.example", "[2001:db8:0::7]", "192.0.2.1"])
    assert bound.hosts == ("api.example", "cdn.example", "192.0.2.1", "203.0.113.10", "[2001:db8::7]")
    assert not bound.takes_plain
    assert Bound().hosts == ()
    assert Bound(iter(["XN--BCHER-KVA.example"])).hosts == ("xn--bcher-kva.example",)


@pytest.mark.parametrize(
    ("hosts", "place", "reason", "at"),
    [
        ([""], 1, HostFault.EMPTY, 0),
        ([".".join(["a" * 63] * 4)], 1, HostFault.TOO_LONG, 253),
        (["a..b"], 1, HostFault.EMPTY_LABEL, 2),
        (["api." + "a" * 64], 1, HostFault.LABEL_TOO_LONG, 67),
        (["api.example", LOGIN], 2, HostFault.CHARACTER, 5),
        (["*.api.example"], 1, HostFault.CHARACTER, 0),
        (["api.example", "cdn.example", "-api.example"], 3, HostFault.HYPHEN, 0),
        (["127.1"], 1, HostFault.ADDRESS, 0),
        (["[2001:db8::7"], 1, HostFault.ADDRESS, 0),
        (["xn--a.example"], 1, HostFault.UNREACHED, 0),
    ],
)
def test_an_entry_that_is_no_host_is_refused_by_its_place(
    hosts: list[str], place: int, reason: HostFault, at: int
) -> None:
    with pytest.raises(BoundError) as raised:
        Bound(hosts)
    refused = raised.value
    assert isinstance(refused, ValueError)
    assert (refused.kind, refused.place, refused.reason, refused.at) == ("not_a_host", place, reason, at)
    said = str(refused)
    assert said.startswith(f"host number {place} a secret is bound to is not a name or an address on its own: ")
    assert said.endswith(f", at byte {at}")
    free = Secret.named("API_KEY", VALUE)
    with pytest.raises(BoundError) as again:
        free.only_to(hosts)
    assert (again.value.place, again.value.reason, again.value.at) == (place, reason, at)


def test_a_refused_entry_is_never_quoted() -> None:
    with pytest.raises(BoundError) as raised:
        Bound([LOGIN])
    for shown in (str(raised.value), repr(raised.value), repr(raised.value.args), repr(vars(raised.value))):
        assert "hunter2" not in shown
        assert "api.example" not in shown


def test_the_hosts_are_a_list_of_texts() -> None:
    one: Any = "api.example"
    wrongs: tuple[tuple[Any, str], ...] = (
        (one, "not one text"),
        (b"api.example", "not one text"),
        (["api.example", 7], "is a str"),
        ([None], "is a str"),
    )
    for wrong, said in wrongs:
        with pytest.raises(TypeError, match=said):
            Bound(wrong)
    free = Secret.of(VALUE)
    with pytest.raises(TypeError, match="not one text"):
        free.only_to(one)
    with pytest.raises(TypeError, match="bound to a Bound"):
        free.bound_to(one)


def test_a_bound_secret_goes_to_its_hosts_over_https_alone() -> None:
    held = key()
    for host in ("api.example", "API.Example.", "api.example."):
        assert held.misdirected(host, True) is None

    unlisted = refusal(held.misdirected("Evil.Example", True))
    assert unlisted == Misdirected(MisdirectedKind.UNLISTED, "API_KEY", "evil.example")
    assert unlisted.kind == "unlisted"
    assert str(unlisted) == (
        "a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY"
    )
    for near in ("www.api.example", "example", "api.example.evil.example", "evilapi.example"):
        assert refusal(held.misdirected(near, True)).reason is MisdirectedKind.UNLISTED

    plain = refusal(held.misdirected("api.example", False))
    assert plain == Misdirected(MisdirectedKind.PLAIN, "API_KEY", "api.example")
    assert plain.kind == "plain"
    assert str(plain) == (
        "a secret bound to hosts goes over https alone, and the request to api.example is plain http,"
        " in the secret API_KEY"
    )
    # The host is read first: plain http to another host is refused for the host.
    assert refusal(held.misdirected("evil.example", False)).reason is MisdirectedKind.UNLISTED


def test_a_bound_secret_goes_to_no_url_without_a_host() -> None:
    held = key()
    for host in (None, "", "api.example:443", "127.1", "a_b.example", "bücher.example"):
        hostless = refusal(held.misdirected(host, True))
        assert hostless == Misdirected(MisdirectedKind.HOSTLESS, "API_KEY", None), host
        assert hostless.kind == "hostless"
        assert str(hostless) == (
            "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds,"
            " in the secret API_KEY"
        )


def test_a_refusal_of_a_secret_without_a_name_names_none() -> None:
    held = Secret.of(VALUE).only_to(["api.example"])
    unlisted = refusal(held.misdirected("evil.example", True))
    assert (unlisted.secret, unlisted.host) == (None, "evil.example")
    assert str(unlisted) == "a secret bound to hosts goes to no other, and evil.example is not one of them"
    assert str(refusal(held.misdirected(None, True))).endswith("every reader finds")
    assert str(refusal(held.misdirected("api.example", False))).endswith("is plain http")


def test_plain_http_is_taken_only_where_the_binding_says_so() -> None:
    listed = Bound(["api.example"])
    over = listed.over_plain()
    assert (listed.takes_plain, over.takes_plain) == (False, True)
    assert over.hosts == listed.hosts
    held = Secret.named("API_KEY", VALUE).bound_to(over)
    assert held.misdirected("api.example", False) is None
    assert held.misdirected("api.example", True) is None
    assert refusal(held.misdirected("evil.example", False)).reason is MisdirectedKind.UNLISTED
    assert (listed.admits("api.example", True), listed.admits("api.example", False)) == (True, False)
    assert (over.admits("api.example", False), over.admits("evil.example", True)) == (True, False)
    assert not listed.admits(None, True)


def test_a_secret_bound_to_nothing_goes_anywhere_and_one_bound_to_no_hosts_nowhere() -> None:
    free = Secret.named("API_KEY", VALUE)
    assert free.bound is None
    assert free.carried() is None
    assert free.misdirected("evil.example", False) is None
    assert free.misdirected(None, False) is None
    nowhere = free.only_to([])
    assert nowhere.bound == Bound()
    assert refusal(nowhere.misdirected("api.example", True)).reason is MisdirectedKind.UNLISTED


def test_a_secret_bound_twice_is_narrowed_and_never_widened() -> None:
    first = Bound(["c.example", "a.example", "b.example"])
    second = Bound(["b.example", "a.example", "192.0.2.1"])
    assert first.narrowed(second).hosts == ("a.example", "b.example")
    assert second.narrowed(first) == first.narrowed(second)
    for one, other, both in ((False, False, False), (True, False, False), (False, True, False), (True, True, True)):
        left = first.over_plain() if one else first
        right = second.over_plain() if other else second
        assert left.narrowed(right).takes_plain is both
    held = Secret.named("API_KEY", VALUE).bound_to(first).only_to(["b.example", "d.example"])
    assert held.bound == Bound(["b.example"])
    assert held.misdirected("b.example", True) is None
    assert refusal(held.misdirected("a.example", True)).reason is MisdirectedKind.UNLISTED
    assert refusal(held.misdirected("d.example", True)).reason is MisdirectedKind.UNLISTED
    assert held.expose() == VALUE
    assert held.name == "API_KEY"


def test_two_lists_are_equal_where_they_take_the_same() -> None:
    one = Bound(["B.example", "a.example"])
    assert one == Bound(["a.example", "b.example."])
    assert hash(one) == hash(Bound(["a.example", "b.example."]))
    assert one != one.over_plain()
    assert one != Bound(["a.example"])
    assert one != ("a.example", "b.example")
    assert repr(one) == "Bound(['a.example', 'b.example'])"
    assert repr(one.over_plain()) == "Bound(['a.example', 'b.example']).over_plain()"


def test_a_binding_and_what_is_made_of_it_are_not_changed() -> None:
    bound: Any = Bound(["api.example"])
    with pytest.raises(AttributeError, match="a Bound is not changed"):
        bound._plain = True
    with pytest.raises(AttributeError, match="a Bound is not changed"):
        del bound._hosts
    assert not hasattr(bound, "__dict__")
    carried: Any = key().carried()
    with pytest.raises(AttributeError):
        carried.name = "OTHER"
    refused: Any = key().misdirected("evil.example", True)
    with pytest.raises(AttributeError):
        refused.host = "api.example"


def test_what_is_made_of_a_bound_secret_keeps_its_hosts() -> None:
    held = key()
    made = held.derived("another-spelling")
    assert (made.name, made.expose(), made.bound) == ("API_KEY", "another-spelling", held.bound)
    assert Secret.of(VALUE).derived("x").bound is None

    expires = datetime(2030, 1, 1, tzinfo=UTC)
    timed = held.with_expires(expires)
    assert (timed.bound, timed.expires, timed.expose()) == (held.bound, expires, VALUE)
    assert timed.derived("x").expires is None
    again = timed.only_to(["api.example", "cdn.example"])
    assert (again.expires, again.bound) == (expires, held.bound)
    assert Secret.named("API_KEY", VALUE).with_expires(expires).bound is None

    assert held.same_as(key())
    assert not held.same_as(Secret.named("API_KEY", VALUE))
    assert not held.same_as(Secret.named("API_KEY", VALUE).only_to(["cdn.example"]))
    assert not held.same_as(Secret.named("API_KEY", VALUE).bound_to(Bound(["api.example"]).over_plain()))


def test_what_carries_a_bound_secret_holds_its_name_and_hosts_alone() -> None:
    carried = key().carried()
    assert carried == Carried("API_KEY", Bound(["api.example"]))
    assert carried is not None
    assert carried.misdirected("api.example", True) is None
    assert carried.misdirected("evil.example", True) == key().misdirected("evil.example", True)
    assert carried.misdirected("api.example", False) == key().misdirected("api.example", False)
    assert carried.misdirected(None, True) == key().misdirected(None, True)
    assert Secret.of(VALUE).only_to(["api.example"]).carried() == Carried(None, Bound(["api.example"]))


def test_a_text_is_bound_to_what_all_its_secrets_take() -> None:
    wide = Secret.named("WIDE", VALUE).only_to(["a.example", "b.example"])
    narrow = Secret.named("NARROW", "other-value").bound_to(Bound(["b.example", "c.example"]).over_plain())
    free = Secret.named("FREE", "free-value")
    text = SecretText.of("a=").and_secret(wide).and_("&b=").and_secret(free).and_("&c=").and_secret(narrow)
    assert text.carried() == [
        Carried("WIDE", Bound(["a.example", "b.example"])),
        Carried("NARROW", Bound(["b.example", "c.example"]).over_plain()),
    ]
    assert text.bound() == Bound(["b.example"])
    assert SecretText.of(narrow).bound() == Bound(["b.example", "c.example"]).over_plain()
    assert SecretText.of("plain").and_secret(free).bound() is None
    assert SecretText.of("plain").and_secret(free).carried() == []
    assert SecretText.empty().bound() is None


def test_a_whole_text_is_one_secret_held_as_the_text_is_and_issued_for_no_time() -> None:
    hook = key().with_expires(datetime(2026, 1, 1, tzinfo=UTC))
    url = SecretText.of("https://api.example/").and_secret(hook).and_secret(Secret("x"))
    whole = url.whole()
    assert (whole.expose(), whole.name, whole.bound) == (url.expose(), "API_KEY", Bound(["api.example"]))
    assert whole.expires is None
    made = url.derived("again")
    assert (made.expose(), made.name, made.bound) == ("again", "API_KEY", Bound(["api.example"]))


def test_nothing_shows_the_value_of_a_bound_secret() -> None:
    held = key()
    text = SecretText.of("Bearer ").and_secret(held)
    refused = held.misdirected("evil.example", True)
    for value in (held, text, held.bound, held.carried(), text.carried(), text.bound(), refused):
        for shown in (str(value), repr(value), f"{value}", f"{value!r}", pprint.pformat({"held": value})):
            assert VALUE not in shown, shown
    assert str(held) == "[REDACTED:API_KEY]"
    assert repr(text) == "Bearer [REDACTED:API_KEY]"
    assert repr(held.carried()) == "Carried(name='API_KEY', bound=Bound(['api.example']))"
    with pytest.raises(TypeError, match="is not pickled"):
        pickle.dumps(held)
