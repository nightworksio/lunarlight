"""Every vector of ``vectors/webhook/``, answered through this package as the
bridge's own runner answers it, and the constants of the crate's
``tables.json``.

A delivery is verified as the package is handed one, by a clock that tells
the vector's ``now``. Where a vector lists
what was seen, the delivery is accepted once, of a store this test keeps.
An ID token is checked by ``lunarlight-openid``, screened first, with no
keys, where its vector says ``screen``, and made the delivery it proved;
the Bot Framework's key set of an ``endorsement`` vector is sorted by the
channel its keys are endorsed for. The vectors under ``sign/`` are signed
and answer their headers, or the kind of the refusal; and every delivery a
vector accepts as signed is signed again, with each of its keys at the time
it carries, and verified back to the same answer, the two schemes signed
with Ed25519 with the key of the first example of RFC 8032."""

from __future__ import annotations

import ast
import base64
import json
from collections import Counter
from datetime import UTC, datetime, timedelta
from itertools import pairwise
from pathlib import Path
from typing import Any

import lunarlight.openid
import lunarlight.webhook
from lunarlight.openid import Rules
from lunarlight.secret import Secret
from lunarlight.webhook import (
    MOST_SIGNATURES,
    MOST_TOLERANCE,
    VENDORS,
    Clock,
    Key,
    PrivateKey,
    Reason,
    Refused,
    Scheme,
    Timing,
    Unsigned,
    Verified,
    bot_framework_endorsement,
    check_bot_framework,
    sign,
    verify,
    verify_token,
)
from lunarlight_testing import ROOT, answer_every, body, shared, tables, vector, without_seams

PEM = (
    "-----BEGIN PRIVATE KEY-----\n"
    + (ROOT / "crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64").read_text("ascii")
    + "-----END PRIVATE KEY-----\n"
)
"""RFC 8032's first key, as PKCS#8 from crypto's fixtures."""

PUBLIC = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
"""Its public half."""

ED25519 = ("discord", "standard_webhooks_asymmetric")
"""The schemes signed with Ed25519, whose vectors hold public keys."""


class Store:
    """A store of the deliveries that were accepted."""

    def __init__(self, seen: list[str]) -> None:
        self.held = set(seen)

    def insert(self, id: str, until: datetime) -> bool:
        if id in self.held:
            return False
        self.held.add(id)
        return True

    def release(self, id: str) -> None:
        self.held.discard(id)


def scheme(given: dict[str, Any]) -> Scheme:
    fields = {name: value for name, value in given.items() if name != "kind"}
    made: Scheme = getattr(Scheme, given["kind"])(**fields)
    return made


def jwks(given: Any) -> Any:
    """The keys as the package takes them: an object, or the text of any
    other JSON value."""
    return given if isinstance(given, dict) else json.dumps(given)


def moment(written: str) -> datetime:
    """The instant ``written`` is, which RFC 3339 writes in either case of its
    letters."""
    return datetime.fromisoformat(written.upper())


def now(given: dict[str, Any]) -> datetime:
    """The vector's ``now``."""
    return moment(given["now"])


def once(given: dict[str, Any], verified: Verified) -> Verified:
    """The delivery, accepted once where the input lists what was seen."""
    if "seen" not in given:
        return verified
    return verified.once(Store(given["seen"]), now(given))


def stopped(given: dict[str, Any]) -> Clock:
    """A clock stopped at the vector's ``now``."""
    told = now(given)
    return lambda: told


def delivered(given: dict[str, Any]) -> Verified:
    if "openid" in given:
        held = given["openid"]
        return verify_token(
            headers=given.get("headers") or [],
            jwks=jwks(held["jwks"]),
            audience=held["audience"],
            email=held["email"],
            clock=stopped(given),
        )
    if "id_token" in given:
        presented = dict(given["id_token"])
        screened = presented.pop("screen", None)
        token = presented.pop("token")
        keys = presented.pop("jwks", None)
        rules = Rules(**presented)
        if screened is True:
            lunarlight.openid.screen(token, rules=rules, clock=stopped(given))
        checked = lunarlight.openid.check(
            token, jwks=None if keys is None else jwks(keys), rules=rules, clock=stopped(given)
        )
        return once(given, Verified.of_token(checked))
    if "bot_framework" in given:
        bot = given["bot_framework"]
        framed = check_bot_framework(
            headers=[(name, value) for name, value in given.get("headers") or []],
            jwks=jwks(bot["jwks"]),
            app_id=bot["app_id"],
            channel=bot["channel"],
            clock=stopped(given),
            cloud=bot.get("cloud"),
        )
        return once(given, Verified.of_token(framed))
    data = body(given, "body")
    assert data is not None
    return once(
        given,
        verify(
            body=data,
            headers=[(name, value) for name, value in given.get("headers") or []],
            keys=[Key(Secret(key["secret"]), key.get("id")) for key in given.get("keys") or []],
            clock=stopped(given),
            vendor=given.get("vendor"),
            scheme=scheme(given["scheme"]) if "scheme" in given else None,
            method=given.get("method"),
            url=given.get("url"),
            tolerance=given.get("tolerance"),
            most_signatures=given.get("most_signatures"),
        ),
    )


def proven(verified: Verified) -> dict[str, Any]:
    return {"proof": verified.proof, "id": verified.id, "key": verified.key, "digest": verified.digest}


def key(given: dict[str, Any]) -> Key | PrivateKey:
    if "pem" in given:
        return PrivateKey(Secret(given["pem"]), given.get("id"))
    return Key(Secret(given["secret"]), given.get("id"))


def signing(given: dict[str, Any]) -> list[tuple[str, str]]:
    """The headers a vector of ``sign/`` is signed with."""
    data = body(given, "body")
    assert data is not None
    return sign(
        body=data,
        key=key(given["key"]),
        at=moment(given["at"]),
        vendor=given.get("vendor"),
        scheme=scheme(given["scheme"]) if "scheme" in given else None,
        id=given.get("id"),
        method=given.get("method"),
        url=given.get("url"),
    )


def endorsement(given: dict[str, Any]) -> Any:
    """The keys of an ``endorsement`` vector's set, endorsed for its channel
    and passed over, or the kind of the refusal."""
    try:
        sorted_out = bot_framework_endorsement(jwks(given["jwks"]), given["channel"])
    except Refused as refused:
        return {"error": refused.kind}
    for passed in sorted_out.passed_over:
        assert sorted_out.passes_over(passed)
    assert not any(key is not None and sorted_out.passes_over(key) for key in sorted_out.endorsed)
    return {"ok": {"endorsed": list(sorted_out.endorsed), "passed_over": list(sorted_out.passed_over)}}


def answer(given: dict[str, Any]) -> Any:
    if "endorsement" in given:
        return endorsement(given["endorsement"])
    if "sign" in given:
        try:
            return {"ok": [[name, value] for name, value in signing(given["sign"])]}
        except Unsigned as refused:
            return {"error": refused.kind}
    try:
        verified = delivered(given)
    except (Refused, lunarlight.openid.Refused) as refused:
        if refused.timing is None:
            return {"error": refused.kind}
        return {"error": refused.kind, "timing": str(refused.timing)}
    assert verified.scheme == asked(given), f"the delivery names the scheme {verified.scheme!r}"
    return {"ok": proven(verified)}


def asked(given: dict[str, Any]) -> str:
    """The name of the scheme a vector's delivery is checked under: its
    vendor, the header of the scheme it describes, or ``openid`` for a
    token."""
    if given.get("vendor"):
        return str(given["vendor"])
    if "scheme" in given:
        return str(given["scheme"]["header"])
    return "openid"


def test_every_vector_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, text = case_text
        given, expected = vector(without_seams(text), "webhook", case)
        return expected, answer(given)

    assert answer_every(((case, (case, text)) for case, text in shared("webhook")), one) > 0


def signed_at(headers: list[tuple[str, str]]) -> datetime | None:
    """The time a delivery's headers carry, as Unix seconds or, where it is
    too large to be seconds, milliseconds: in a header of its own, as a
    ``t=`` entry, or before a ``;``."""

    def digits(text: str) -> int | None:
        return int(text) if text != "" and text.isascii() and text.isdigit() else None

    found: int | None = None
    for name, value in headers:
        if "timestamp" in name.lower():
            found = digits(value)
        else:
            entries = [
                digits(entry.strip().removeprefix("t=")) for entry in value.split(",") if entry.strip().startswith("t=")
            ]
            entries = [entry for entry in entries if entry is not None]
            if entries:
                found = entries[0]
            elif ";" in value:
                found = digits(value.split(";", 1)[0])
        if found is not None:
            break
    if found is None:
        return None
    if found > 100_000_000_000:
        # Counted in whole milliseconds, so that no float rounds the time.
        return datetime.fromtimestamp(found // 1000, tz=UTC) + timedelta(milliseconds=found % 1000)
    return datetime.fromtimestamp(found, tz=UTC)


def signed_again(case: str, given: dict[str, Any]) -> list[tuple[list[list[str]], list[dict[str, Any]]]]:
    """The delivery of ``given`` signed again, each time with a key it is to
    be verified with, and those keys."""
    carried = [(name, value) for name, value in given["headers"]]
    at = signed_at(carried) or now(given)
    named: dict[str, Any] = {field: given[field] for field in ("vendor", "method", "url") if field in given}
    if "scheme" in given:
        named["scheme"] = scheme(given["scheme"])
    delivery_id = next((value for name, value in carried if name.lower() == "webhook-id"), None)
    data = body(given, "body")
    assert data is not None
    keys = given["keys"]
    if given.get("vendor") in ED25519:
        named_id = next((one["id"] for one in keys if isinstance(one.get("id"), str)), None)
        written = sign(body=data, key=PrivateKey(Secret(PEM), named_id), at=at, id=delivery_id, **named)
        public = PUBLIC if given["vendor"] == "discord" else "whpk_" + base64.b64encode(bytes.fromhex(PUBLIC)).decode()
        return [([list(one) for one in written], [{"secret": public, "id": named_id}])]
    again = []
    for one in keys:
        try:
            written = sign(body=data, key=Key(Secret(one["secret"]), one.get("id")), at=at, id=delivery_id, **named)
        except Unsigned as refused:
            if refused.kind == "unusable_key":
                continue
            raise AssertionError(f"{case}: {refused}") from refused
        again.append(([list(header) for header in written], keys))
    return again


def test_every_signed_delivery_is_signed_again_to_the_same_answer() -> None:
    signed: Counter[str] = Counter()
    reproduced: Counter[str] = Counter()
    for case, text in shared("webhook"):
        given, expected = vector(without_seams(text), "webhook", case)
        if signs_again(given, expected):
            resigned(case, given, expected, signed, reproduced)
    for name in VENDORS:
        if signs_nothing(name):
            continue
        assert name in signed, f"{name} is signed by no vector"
        assert name in ED25519 or name in reproduced, f"{name} is signed as no vector carries it"


def signs_again(given: dict[str, Any], expected: dict[str, Any]) -> bool:
    """Whether a vector is a delivery its keys verify as signed, which is
    signed again."""
    by_key = all(field not in given for field in ("openid", "id_token", "sign", "endorsement"))
    return by_key and expected.get("ok", {}).get("proof") == "signed"


def resigned(
    case: str, given: dict[str, Any], expected: dict[str, Any], signed: Counter[str], reproduced: Counter[str]
) -> None:
    """The delivery of ``case`` signed again, each time verified to the
    answer ``expected``, and counted under its vendor in ``signed``, and in
    ``reproduced`` where the headers written are ones the delivery carries."""
    name = given.get("vendor") or "own"
    carried = [(header, value) for header, value in given["headers"]]
    again = signed_again(case, given)
    assert again, f"{case}: no key signs it"
    for written, keys in again:
        sent = {**given, "headers": written, "keys": keys}
        # The keys it is signed again with are this test's own, so the key
        # that held is not the vector's to say.
        answered = {field: value for field, value in proven(delivered(sent)).items() if field != "key"}
        assert answered == {field: value for field, value in expected["ok"].items() if field != "key"}, case
        signed[name] += 1
        if carries(carried, written):
            reproduced[name] += 1


def carries(carried: list[tuple[str, str]], written: list[list[str]]) -> bool:
    """Whether every header ``written`` is one of those ``carried``, its
    name in either case and its value as it is."""
    return all(any(own.lower() == header.lower() and its == value for own, its in carried) for header, value in written)


def signs_nothing(vendor: str) -> bool:
    """Whether the scheme of ``vendor`` signs nothing, which it tells by
    refusing a key as presented."""
    try:
        sign(body=b"", key=Key(Secret("x")), at=datetime(1970, 1, 1, tzinfo=UTC), vendor=vendor)
    except Unsigned as refused:
        return refused.kind == "presented"
    return False


def test_the_constants_are_the_crates() -> None:
    held = tables("webhook")
    assert list(VENDORS) == held["VENDORS"]
    assert [reason.value for reason in Reason] == [row[0] for row in held["REFUSALS"]]
    assert [timing.value for timing in Timing] == [row[0] for row in held["TIMINGS"]]
    assert held["MOST_SIGNATURES"] == MOST_SIGNATURES
    assert held["MOST_TOLERANCE"] == MOST_TOLERANCE


def documented(name: str) -> list[list[str]]:
    """The value of each member of the enumeration ``name``, with what the
    package's source says of it."""
    source = Path(str(lunarlight.webhook.__file__)).read_text("utf-8")
    body = next(one.body for one in ast.parse(source).body if isinstance(one, ast.ClassDef) and one.name == name)
    return [
        [ast.literal_eval(member.value), ast.literal_eval(said.value)]
        for member, said in pairwise(body)
        if isinstance(member, ast.Assign) and isinstance(said, ast.Expr)
    ]


def test_what_a_reason_says_is_what_the_crate_s_catalog_does() -> None:
    held = tables("webhook")
    assert documented("Reason") == held["REFUSALS"]
    assert documented("Timing") == [[name, f"It {said}."] for name, said in held["TIMINGS"]]
