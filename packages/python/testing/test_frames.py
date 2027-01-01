"""No frame of a package holds the plain text of a secret it was handed as
one, at any line of any public call: an error reporter that shows the locals
of each frame an error went through would show it.

``CALLS`` is every public call of every package that takes a secret, or
answers one, and a call that is in no row of it fails the test, so one that
is added is held to this too. What a caller hands over as plain text, a token
or a line of a log, is a local of the caller's own, and is not looked for.
"""

from __future__ import annotations

import importlib
import inspect
import json
import re
from base64 import b32encode, urlsafe_b64encode
from collections.abc import Callable, Iterator
from dataclasses import replace
from datetime import UTC, datetime
from enum import Enum
from types import FunctionType, ModuleType
from typing import Any

import pytest

from lunarlight.cassette import Recorder, Replay, Request, Response, Scrub
from lunarlight.cloudevents import Event
from lunarlight.doctor import Check, Evidence, Report, Status
from lunarlight.egress import Egress, Opened
from lunarlight.hls import every, rewrite, rewrite_every
from lunarlight.hls import read as read_playlist
from lunarlight.locale import Range, Tag
from lunarlight.messageformat import Number, PluralForms
from lunarlight.openid import Rules, check, screen
from lunarlight.problem import Came, Declared, Problem, Remedy, Step, document, folded
from lunarlight.redact import Gate, Learned, Redactor, Shape, spellings, spellings_in_either_case
from lunarlight.schedule import Zone
from lunarlight.secret import Bound, HoldsSecret, Lent, Secret, SecretHeader, SecretText, without_secrets
from lunarlight.session import check as check_sent
from lunarlight.session import draw
from lunarlight.session import key as session_key
from lunarlight.statement import Options
from lunarlight.token import Codes, Totp, hash_holds, hash_of, mint, random_token, read
from lunarlight.token import Key as Signing
from lunarlight.trace import Endpoint, Export, Logger, Meter, Sent, Tracer
from lunarlight.webauthn import RelyingParty
from lunarlight.webhook import Key, PrivateKey, sign, verify
from lunarlight_native import Refusal
from lunarlight_testing import held_in_frames

PACKAGES = (
    "cassette",
    "cloudevents",
    "doctor",
    "egress",
    "hls",
    "http",
    "locale",
    "messageformat",
    "openid",
    "problem",
    "redact",
    "schedule",
    "secret",
    "session",
    "statement",
    "token",
    "trace",
    "webauthn",
    "webhook",
)

VALUE = "hunter2-made-for-this-test-of-every-frame"
HELD = Secret.named("API_TOKEN", VALUE)
TEXT = SecretText(["Bearer ", HELD])
AT = datetime(2026, 12, 27, 13, tzinfo=UTC)
COLLECTOR = "https://collector.example/v1/traces"
RULES = Rules(issuers=["https://issuer.example"], audiences=["app"], access_token=HELD, code=HELD)
PROBLEM = Problem(
    declared=Declared("ACME_E0001", 409, "It has shipped", "Return it.", "https://acme.example/errors"),
    what=VALUE,
    means=VALUE,
    todo=VALUE,
    detail=VALUE,
    todo_at=VALUE,
    remedies=[Remedy(VALUE, VALUE)],
    steps=[Step(VALUE, Came.FAILED, VALUE)],
    members=[("held", f'"{VALUE}"')],
)
PLAYLIST = b"#EXTM3U\n#EXTINF:6,\nseg.ts\n"
SIGNED = SecretText(["https://media.example/", HELD, "/main.m3u8"])
"""An address whose secret is in its path, which every address of the
playlist it was fetched from is resolved with."""
JWK = Secret(json.dumps({"kty": "oct", "k": urlsafe_b64encode(VALUE.encode()).decode().rstrip("=")}))
SIGNING = Signing("2026", JWK)
TOTP = b32encode(b"1234567890" * 2).decode()
ENDPOINT = Endpoint.json(Secret(f"{COLLECTOR}?token={VALUE}")).header("authorization", HELD)


def reported() -> None:
    check = Check(
        "token", "A token", Status.FAIL, "It is old.", "It ends.", "Renew it.", None, [Evidence("seen", TEXT)]
    )
    Report("notes", [check]).text()


def looked_up(host: str) -> list[str]:
    return ["192.88.99.10"]


def recorded() -> None:
    scrub = Scrub(knowing=[HELD], replacing=[(Secret(f"{VALUE}-2"), "a name")])
    recorder = Recorder(lambda request: Response(200), scrub=scrub, clock=lambda: AT)
    request = Request("GET", SecretText(["https://api.example/?token=", HELD]), [("authorization", TEXT)])
    recorder.send(request)
    cassette = recorder.cassette()
    Replay(cassette).send(request)
    cassette.scrubbed(scrub)


def refused(call: Callable[[], object]) -> None:
    with pytest.raises(Refusal):
        call()


def delivered() -> None:
    headers = sign(body=b"{}", key=Key(HELD), at=AT, vendor="github")
    verify(body=b"{}", headers=headers, keys=[Key(HELD)], clock=lambda: AT, vendor="github")


def learned() -> Learned:
    held = Learned(8, known=[HELD]).timed(lambda: AT)
    held.keep(HELD)
    return held


def traced() -> Export:
    tracer = Tracer("notes", ENDPOINT, Redactor(known=[HELD]), clock=lambda: 1000.0)
    span = tracer.begin("work")
    assert span is not None
    span.end()
    export = tracer.take()
    assert export is not None
    return export


def lent() -> None:
    held = Lent()
    held.place(HELD)
    held.pieces(TEXT)
    held.text([{"plain": "Bearer "}, {"secret": 0}])
    assert (held.names()[0], held.bounds()[0], len(held.expose())) == ("API_TOKEN", None, 2)


def flushed() -> None:
    meter = Meter("notes", Redactor(), "delta", clock=lambda: 1000.0)
    meter.counter("asked").add(1)
    meter.take(ENDPOINT)
    meter.flush(ENDPOINT, lambda export: Sent(200, body=b"{}"))


CALLS: dict[str, Callable[[], object]] = {
    "cassette.Cassette.scrubbed": recorded,
    "cassette.Recorder.__init__": recorded,
    "cassette.Recorder.send": recorded,
    "cassette.Replay.send": recorded,
    "cassette.Request.__init__": recorded,
    "cassette.Scrub.__init__": recorded,
    "doctor.Check.__init__": reported,
    "doctor.Evidence.__init__": reported,
    "doctor.Report.__init__": reported,
    "egress.Egress.dialing": lambda: Egress().dialing("api.out-there", 443, looked_up, tls=True, writes=[HELD]),
    "egress.Egress.opening": lambda: Egress().opening("wss://api.out-there/", looked_up, headers=[("a", TEXT)]),
    "egress.Opened.__init__": lambda: Opened(TEXT, None),
    "hls.every": lambda: every(PLAYLIST, address=SIGNED),
    "hls.read": lambda: read_playlist(PLAYLIST, address=SIGNED),
    "hls.rewrite": lambda: rewrite(PLAYLIST, [SIGNED], address=SIGNED),
    "hls.rewrite_every": lambda: rewrite_every(PLAYLIST, [SIGNED], address=SIGNED),
    "redact.Redactor.__init__": lambda: Redactor(known=[HELD], handed=[HELD], marker_key=HELD),
    "redact.Gate.__init__": lambda: Gate([HELD]),
    "redact.Learned.__init__": lambda: Learned(8, known=[HELD], marker_key=HELD),
    "redact.Learned.keep": lambda: learned().keep(HELD.with_expires(AT)),
    "redact.Learned.keep_until": lambda: learned().keep_until(HELD, AT),
    "redact.Learned.sent": lambda: learned().sent(TEXT),
    "redact.Learned.redactor": lambda: learned().redactor(),
    "redact.Learned.gate": lambda: learned().gate(),
    "redact.spellings": lambda: spellings(HELD),
    "redact.spellings_in_either_case": lambda: spellings_in_either_case(HELD),
    "openid.Rules.__init__": lambda: Rules(issuers=[], audiences=[], access_token=HELD, code=HELD),
    "openid.check": lambda: refused(lambda: check(HELD, jwks={"keys": []}, rules=RULES, clock=lambda: AT)),
    "openid.screen": lambda: refused(lambda: screen(HELD, rules=RULES, clock=lambda: AT)),
    "problem.Problem.__init__": lambda: replace(PROBLEM, cause=PROBLEM),
    "problem.document": lambda: document(replace(PROBLEM, cause=PROBLEM)),
    "problem.folded": lambda: folded([PROBLEM, PROBLEM]),
    "secret.HoldsSecret.__init__": lambda: HoldsSecret(HELD),
    "secret.HoldsSecret.name": lambda: HoldsSecret(HELD).name(),
    "secret.HoldsSecret.redacted": lambda: HoldsSecret(HELD).redacted(),
    "secret.Lent.pieces": lent,
    "secret.Lent.place": lent,
    "secret.Secret.__init__": lambda: Secret(VALUE),
    "secret.Secret.bound_to": lambda: HELD.bound_to(Bound(["api.example"])).bound_to(Bound([])),
    "secret.Secret.carried": lambda: HELD.only_to(["api.example"]).carried(),
    "secret.Secret.derived": lambda: HELD.derived(VALUE),
    "secret.Secret.expired_at": lambda: HELD.with_expires(AT).expired_at(AT),
    "secret.Secret.expose": lambda: HELD.expose(),
    "secret.Secret.expose_bytes": lambda: HELD.expose_bytes(),
    "secret.Secret.matches": lambda: HELD.matches("another"),
    "secret.Secret.misdirected": lambda: HELD.only_to(["api.example"]).misdirected("evil.example", True),
    "secret.Secret.named": lambda: Secret.named("API_TOKEN", VALUE),
    "secret.Secret.of": lambda: Secret.of(VALUE),
    "secret.Secret.only_to": lambda: HELD.only_to(["api.example"]),
    "secret.Secret.redacted": lambda: HELD.redacted(),
    "secret.Secret.same_as": lambda: HELD.same_as(HELD),
    "secret.Secret.stand_in": lambda: Secret.stand_in("API_TOKEN"),
    "secret.Secret.with_expires": lambda: HELD.with_expires(AT),
    "secret.Secret.with_name": lambda: HELD.with_name("OTHER_TOKEN"),
    "secret.SecretHeader.__init__": lambda: SecretHeader("authorization", TEXT),
    "secret.SecretHeader.redacted": lambda: SecretHeader("x-note", TEXT).redacted(),
    "secret.SecretHeader.shown": lambda: SecretHeader.shown([SecretHeader("link", TEXT), SecretHeader("cookie", HELD)]),
    "secret.SecretHeader.withholds": lambda: SecretHeader.withholds("authorization"),
    "secret.SecretText.__init__": lambda: SecretText([HELD]),
    "secret.SecretText.and_": lambda: TEXT.and_("!"),
    "secret.SecretText.and_secret": lambda: TEXT.and_secret(HELD),
    "secret.SecretText.bound": lambda: TEXT.and_secret(HELD.only_to(["api.example"])).bound(),
    "secret.SecretText.carried": lambda: TEXT.and_secret(HELD.only_to(["api.example"])).carried(),
    "secret.SecretText.derived": lambda: TEXT.and_secret(HELD.only_to(["api.example"])).derived(VALUE),
    "secret.SecretText.empty": lambda: SecretText.empty(),
    "secret.SecretText.expose": lambda: TEXT.expose(),
    "secret.SecretText.holds_secret": lambda: TEXT.holds_secret(),
    "secret.SecretText.of": lambda: SecretText.of(HELD),
    "secret.SecretText.redacted": lambda: TEXT.redacted(),
    "secret.SecretText.redacted_with": lambda: TEXT.redacted_with(Secret.redacted),
    "secret.SecretText.secrets": lambda: TEXT.secrets(),
    "secret.SecretText.whole": lambda: TEXT.whole(),
    "secret.SecretText.without_credentials": lambda: TEXT.without_credentials(),
    "secret.without_secrets": lambda: without_secrets("a line", [HELD, Secret(VALUE)], Secret.redacted),
    "session.check": lambda: check_sent(["https://notes.example"], "POST", None, None, (HELD, HELD)),
    "session.key": lambda: session_key(HELD),
    "token.Codes.__init__": lambda: Codes(HELD, 8),
    "token.Codes.holds": lambda: refused(lambda: Codes(JWK).holds("none", "sign-in", "ada", HELD)),
    "token.Codes.kept": lambda: refused(lambda: Codes(JWK).kept("sign-in", "ada", HELD)),
    "token.Totp.__init__": lambda: refused(lambda: Totp(HELD, None)),
    "token.hash_holds": lambda: refused(lambda: hash_holds(HELD, "none")),
    "token.hash_of": lambda: hash_of(HELD),
    "token.mint": lambda: refused(lambda: mint(SIGNING, "invite", 0, AT, bytes(16))),
    "token.read": lambda: refused(lambda: read(HELD, [SIGNING], "invite", AT)),
    "trace.Endpoint.__init__": lambda: Endpoint("json", Secret(f"{COLLECTOR}/{VALUE}"), None, [("a", HELD)]),
    "trace.Endpoint.grpc": lambda: Endpoint.grpc(Secret(f"https://collector.example/{VALUE}"), "traces"),
    "trace.Endpoint.header": lambda: ENDPOINT.header("x-key", HELD),
    "trace.Endpoint.json": lambda: Endpoint.json(Secret(f"{COLLECTOR}/{VALUE}")),
    "trace.Endpoint.protobuf": lambda: Endpoint.protobuf(Secret(f"{COLLECTOR}/{VALUE}")),
    "trace.Logger.__init__": lambda: Logger("notes", ENDPOINT, Redactor()),
    "trace.Meter.flush": flushed,
    "trace.Meter.take": flushed,
    "trace.Tracer.__init__": traced,
    "trace.Tracer.take": traced,
    "webhook.Key.__init__": lambda: Key(HELD, "2026"),
    "webhook.PrivateKey.__init__": lambda: PrivateKey(HELD, "2026"),
    "webhook.sign": delivered,
    "webhook.verify": delivered,
}

SECRETS = {"HoldsSecret", "Secret", "SecretHeader", "SecretText"}
"""The classes that are a secret, whose every public call is in the table."""

TAKES = re.compile(
    r"\b(?:Check|Endpoint|Evidence|HoldsSecret|Key|PrivateKey|Problem|Request|Rules|Scrub|Secret|SecretText)\b"
)
"""What a parameter is said to be that is a secret, is made of one or holds the
texts one may be in."""


def methods(held: type) -> Iterator[tuple[str, FunctionType]]:
    """Each public method ``held`` has of its own, and how it is made."""
    for name, found in vars(held).items():
        made = found.__func__ if isinstance(found, classmethod | staticmethod) else found
        if isinstance(made, FunctionType) and (name == "__init__" or not name.startswith("_")):
            yield name, made


def public(package: ModuleType) -> Iterator[tuple[str, FunctionType, bool]]:
    """Each public function and method of ``package``, by its name in the
    table, and whether it is one of a secret's own."""
    for name in package.__all__:
        found = getattr(package, name)
        if isinstance(found, FunctionType):
            yield name, found, False
        elif inspect.isclass(found):
            for method, made in methods(found):
                yield f"{name}.{method}", made, name in SECRETS


def takes_a_secret(call: FunctionType) -> bool:
    given: Any = inspect.signature(call).parameters.values()
    return any(TAKES.search(str(one.annotation)) for one in given)


@pytest.mark.parametrize("name", PACKAGES)
def test_every_public_call_that_takes_a_secret_is_in_the_table(name: str) -> None:
    calls = public(importlib.import_module(f"lunarlight.{name}"))
    wanted = {f"{name}.{one}" for one, call, own in calls if own or takes_a_secret(call)}
    assert wanted <= set(CALLS)


@pytest.mark.parametrize("name", CALLS)
def test_no_frame_of_a_package_holds_what_a_secret_does(name: str) -> None:
    assert held_in_frames(CALLS[name], VALUE) == set()


def totp() -> Totp:
    return Totp(Secret(TOTP), None)


DRAWN: dict[str, Callable[[], Secret]] = {
    "session.draw": lambda: draw(bytes(range(32))).id,
    "token.Codes.mint": lambda: Codes(JWK, 8).mint("sign-in", "ada", bytes(range(64))).code,
    "token.Totp.base32": lambda: totp().base32(),
    "token.Totp.code": lambda: totp().digits(8).code(1),
    "token.Totp.uri": lambda: totp().uri("Notes", "ada"),
    "token.mint": lambda: mint(SIGNING, "invite", 60, AT, bytes(range(16))).token,
    "token.random_token": lambda: random_token(bytes(range(32))).token,
}
"""Every public call that answers a secret the engine or the package makes,
by that secret, the same each time from the same bytes and instant."""


@pytest.mark.parametrize("name", DRAWN)
def test_no_frame_of_a_package_holds_what_a_secret_it_makes_does(name: str) -> None:
    made = DRAWN[name]().expose()
    assert held_in_frames(DRAWN[name], made) == set()


def test_a_frame_that_holds_a_value_is_seen() -> None:
    seen = held_in_frames(lambda: Secret.of(VALUE), VALUE, frozenset())
    assert "lunarlight.secret._secret.Secret.of: value" in seen
    assert "lunarlight.secret._secret.Secret.__init__: value" in seen


MADE: dict[str, Callable[[], object]] = {
    "cloudevents.Event": lambda: Event(id="1", source="/s", type="t"),
    "locale.Range": lambda: Range.parse("nl-*"),
    "locale.Tag": lambda: Tag.parse("nl-NL"),
    "messageformat.Number": lambda: Number(1),
    "messageformat.PluralForms": lambda: PluralForms.parse("nplurals=2; plural=n != 1;"),
    "redact.Shape": lambda: Shape("ticket", "T-[0-9]+"),
    "schedule.Zone": lambda: Zone.named("Europe/Amsterdam"),
    "secret.Bound": lambda: Bound(["api.example"]),
    "statement.Options": lambda: Options(year=2026),
    "webauthn.RelyingParty": lambda: RelyingParty(
        '{"id":"example.org","name":"Example","origins":["https://example.org"]}'
    ),
}
"""What is made of no secret and shows itself."""


@pytest.mark.parametrize("name", MADE)
def test_what_is_not_made_yet_is_shown_at_every_line(name: str) -> None:
    assert repr(MADE[name]()).startswith(name.split(".")[1])
    assert held_in_frames(MADE[name], VALUE) == set()


def test_what_a_refused_call_was_making_says_that_it_is_not_made() -> None:
    assert repr(Shape.__new__(Shape)) == "Shape(not made)"
    assert repr(Secret.__new__(Secret)) == "Secret(not made)"


def shows_itself(made: type) -> bool:
    """Whether ``made`` writes a ``repr`` of its own: not one a dataclass or a
    named tuple is given, nor an enum's, whose members are whole."""
    if "__repr__" not in vars(made) or issubclass(made, tuple | Enum):
        return False
    written: Any = inspect.unwrap(vars(made)["__repr__"])
    # What a dataclass is given is compiled from a text, of no file.
    return bool(written.__code__.co_filename != "<string>")


@pytest.mark.parametrize("name", PACKAGES)
def test_no_class_raises_where_it_is_shown_before_it_is_made(name: str) -> None:
    package = importlib.import_module(f"lunarlight.{name}")
    for one in package.__all__:
        found = getattr(package, one)
        if inspect.isclass(found) and shows_itself(found):
            assert repr(found.__new__(found)) == f"{one}(not made)"
