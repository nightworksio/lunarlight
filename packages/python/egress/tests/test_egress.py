"""What a policy says beside its vectors: that its values are the crate's,
what a refused entry says and does not, what a resolver may answer, and that
a handshake's secret is lent and never shown."""

from __future__ import annotations

from collections.abc import Iterable
from ipaddress import ip_address

import pytest

from lunarlight.egress import Address, Dialed, Egress, NotAHost, Outward, Refused, SpecialUse, _looked_up
from lunarlight.secret import HostFault, Misdirected, MisdirectedKind, Secret, SecretText
from lunarlight_native import Fault, _native
from lunarlight_testing import tables

VALUE = "tok-not-a-real-token"


def nobody(host: str) -> Iterable[Address]:
    raise AssertionError(f"{host} was looked up")


def test_the_values_of_a_policy_are_the_crate_s() -> None:
    crate = tables("egress")
    assert [value.value for value in Outward] == crate["OUTWARD"]
    assert [value.value for value in SpecialUse] == crate["SPECIAL_USE"]


@pytest.mark.parametrize(
    ("lists", "place", "reason", "at"),
    [
        ({"hosts": ["api.example", f"https://{VALUE}@api.example"]}, 2, HostFault.CHARACTER.value, 5),
        ({"one_label": ["db", "api.example"]}, 2, "labels", 3),
    ],
)
def test_an_entry_that_is_no_host_is_told_by_its_place_and_not_quoted(
    lists: dict[str, list[str]], place: int, reason: str, at: int
) -> None:
    hosts, one_label = lists.get("hosts"), lists.get("one_label", ())
    with pytest.raises(NotAHost) as refused:
        Egress(hosts=hosts, one_label=one_label)
    assert (refused.value.place, refused.value.reason, refused.value.at) == (place, reason, at)
    assert VALUE not in str(refused.value)


def test_an_address_of_its_own_that_is_none_is_refused() -> None:
    with pytest.raises(ValueError, match="cannot be read"):
        Egress(own=["here"])


def test_an_address_is_a_text_or_an_ipaddress() -> None:
    def resolve(host: str) -> Iterable[Address]:
        assert host == "api.out-there"
        return (address for address in (ip_address("192.88.99.10"), "2000::7"))

    policy = Egress(own=[ip_address("192.88.99.11")])
    assert policy.dialing("api.out-there", 443, resolve, tls=True) == Dialed(
        "api.out-there", ("192.88.99.10", "2000::7")
    )
    held = [ip_address("192.88.99.11")]
    with pytest.raises(Refused) as refused:
        policy.dialing("api.out-there", 443, nobody, tls=True, held=held)
    assert refused.value.kind == "own"


def test_what_a_resolver_raises_is_the_cause_and_is_not_quoted() -> None:
    failure = OSError(f"no answer for {VALUE}")

    def resolve(host: str) -> Iterable[Address]:
        raise failure

    with pytest.raises(Refused) as refused:
        Egress().dialing("api.out-there", 443, resolve, tls=True)
    assert refused.value.kind == "unresolved"
    assert refused.value.__cause__ is failure
    assert VALUE not in str(refused.value)


def test_an_interrupt_of_a_resolver_ends_the_dial_and_is_no_refusal() -> None:
    def resolve(host: str) -> Iterable[Address]:
        raise KeyboardInterrupt

    with pytest.raises(KeyboardInterrupt):
        Egress().dialing("api.out-there", 443, resolve, tls=True)


def test_a_dial_writes_a_secret_in_the_clear_only_where_it_says_so() -> None:
    token = Secret.named("API_TOKEN", VALUE).only_to(["api.out-there"])

    def resolve(host: str) -> Iterable[Address]:
        return ["192.88.99.10"]

    assert Egress().dialing("api.out-there", 25, resolve, tls=False, writes=[token]).host == "api.out-there"
    with pytest.raises(Refused) as refused:
        Egress().dialing("api.out-there", 25, resolve, tls=False, writes=[token], cleartext=True)
    assert refused.value.misdirected == Misdirected(MisdirectedKind.PLAIN, "API_TOKEN", "api.out-there")


def test_a_resolver_that_answers_no_address_is_a_value_error() -> None:
    with pytest.raises(ValueError, match="a resolver answers a list of addresses"):
        Egress().dialing("api.out-there", 443, lambda host: ["here"], tls=True)


def test_a_name_the_policy_refuses_as_it_is_written_is_not_looked_up() -> None:
    for host, kind in (("db", "one_label"), ("printer.local", "special_use"), ("10.0.0.7", "internal")):
        with pytest.raises(Refused) as refused:
            Egress().dialing(host, 443, nobody, tls=True)
        assert refused.value.kind == kind
        assert refused.value.__cause__ is None


def test_a_handshake_keeps_its_secrets_and_sends_none_in_the_clear() -> None:
    token = Secret.named("API_TOKEN", VALUE)
    url = SecretText(["wss://api.out-there/?token=", token])
    opened = Egress().opening(url, lambda host: ["192.88.99.10"], headers=[("authorization", token)])
    assert opened.url.segments == url.segments
    assert opened.addresses == ("192.88.99.10",)
    assert VALUE not in repr(opened)
    with pytest.raises(Refused) as refused:
        Egress().opening(SecretText(["ws://api.out-there/?token=", token]), lambda host: ["192.88.99.10"])
    assert refused.value.kind == "cleartext"
    assert VALUE not in str(refused.value)


def test_a_secret_bound_elsewhere_is_named_and_never_shown() -> None:
    token = Secret.named("API_TOKEN", VALUE).only_to(["api.out-there"])
    unbound = Secret(VALUE)
    with pytest.raises(Refused) as dialed:
        Egress().dialing("evil.out-there", 465, nobody, tls=True, writes=[unbound, token])
    with pytest.raises(Refused) as opened:
        Egress().opening("wss://evil.out-there/", nobody, headers=[("a", unbound), ("b", token)])
    for refused in (dialed.value, opened.value):
        assert refused.kind == "misdirected"
        assert refused.misdirected == Misdirected(MisdirectedKind.UNLISTED, "API_TOKEN", "evil.out-there")
        assert VALUE not in f"{refused} {refused!r}"


def test_what_a_dial_writes_is_a_secret() -> None:
    with pytest.raises(TypeError):
        Egress().dialing("api.out-there", 465, nobody, tls=True, writes=[VALUE])  # type: ignore[list-item]


def test_a_url_is_shown_without_what_may_be_a_credential() -> None:
    url = f"wss://api.out-there/live?token={VALUE}"
    opened = Egress().opening(url, lambda host: ["192.88.99.10"])
    assert opened.url.expose() == url
    assert repr(opened) == "Opened(wss://api.out-there/live?[REDACTED], addresses=('192.88.99.10',))"


class _Asking:
    """An engine that asks the host ``question``, which no resolver answers."""

    def __init__(self, question: str) -> None:
        self.question = question

    def answer(self, _: str) -> object:
        raise AssertionError("it was answered")


@pytest.mark.parametrize("question", ['{"port": "clock", "call": "now"}', '{"port": "resolver", "call": "names"}'])
def test_a_question_that_is_none_of_a_resolver_is_a_fault(question: str, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_native, "Task", _Asking)
    with pytest.raises(Fault, match="does not answer"):
        _looked_up(lambda: _Asking(question), nobody)
