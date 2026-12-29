"""The vectors of ``vectors/egress/`` a binding answers, through this
package: the dials and the WebSocket handshakes a policy judges, with every
name looked up in the vector's ``names``, and the ranges refused as
internal. A proxy's URL and a list of pins are marked as the bridge's to pass
over, and a client's requests and a proxy's tunnel as the crate's alone."""

from __future__ import annotations

from typing import Any

from lunarlight.egress import Egress, Outward, Refused, Resolver, SpecialUse, internal_ranges
from lunarlight.secret import Bound, Secret
from lunarlight_testing import answer_every, shared, vector

KINDS = ("dial", "handshake", "ranges")
"""The kinds of case this package answers, and every one it reads."""


def policy(given: dict[str, Any]) -> Egress:
    """The policy a vector writes, a part it leaves out the package's own."""
    parts = dict(given)
    if "outward" in parts:
        parts["outward"] = Outward(parts["outward"])
    if "special_use" in parts:
        parts["special_use"] = SpecialUse(parts["special_use"])
    return Egress(**parts)


def resolver(names: dict[str, Any]) -> Resolver:
    """What answers from ``names``: the addresses a name stands for, in
    whatever case it is asked, nothing for one it does not hold, and a
    failure for one it fails."""
    held = {name.lower(): answer for name, answer in names.items()}

    def resolve(host: str) -> list[str]:
        found = held.get(host.lower(), [])
        if isinstance(found, str):
            raise OSError(found)
        return list(found)

    return resolve


def token(bound: dict[str, Any] | None) -> Secret:
    """The secret a connection carries, under the name and bound to the hosts
    ``bound`` says, or under none and to nothing where it is ``None``."""
    if bound is None:
        return Secret("tok-4f9a")
    hosts = Bound(bound["hosts"])
    return Secret("tok-4f9a", bound["name"]).bound_to(hosts.over_plain() if bound["plain"] else hosts)


def answer(kind: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, a case of ``kind``."""
    if kind == "ranges":
        return internal_ranges()
    judge, resolve = policy(given["policy"]), resolver(given["names"])
    carried = token(given.get("bound"))
    if kind == "dial":
        dialed = judge.dialing(
            given["host"],
            given["port"],
            resolve,
            tls=given["tls"],
            writes=[carried],
            cleartext=given.get("cleartext", False),
            held=given["held"],
        )
        said, addresses = {"host": dialed.host}, dialed.addresses
    else:
        headers = [("authorization", carried)] if given["signed"] else []
        opened = judge.opening(given["url"], resolve, headers=headers, cleartext=given["cleartext"], held=given["held"])
        said, addresses = {"url": opened.url.expose()}, opened.addresses
    return {**said, "addresses": None if addresses is None else list(addresses)}


def refusal(refused: Refused, given: dict[str, Any]) -> dict[str, Any]:
    """What a refusal of ``given`` says, with the reason of one that would
    take a secret elsewhere, which names the secret that was bound."""
    misdirected = refused.misdirected
    if misdirected is None:
        return {"error": refused.kind}
    assert misdirected.secret == given["bound"]["name"]
    return {"error": refused.kind, "reason": misdirected.kind}


def test_every_vector_is_answered_as_it_expects() -> None:
    texts = dict(shared("egress"))
    assert {case.split("/")[0] for case in texts} == set(KINDS)

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(texts[case], "egress", case)
        try:
            return expected, {"ok": answer(case.split("/")[0], given)}
        except Refused as refused:
            return expected, refusal(refused, given)

    assert answer_every(((case, case) for case in texts), one) == 87
