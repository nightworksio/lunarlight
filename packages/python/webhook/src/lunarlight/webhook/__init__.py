"""Verifying a webhook's delivery and accepting it once, checking an
OpenID Connect ID token, and signing a delivery as its vendor would, with
the engine of the Rust crate ``lunarlight-webhook``, reached through
``lunarlight-native``.

:func:`verify` holds a delivery to its vendor's scheme, one of
:data:`VENDORS` or a :class:`Scheme` of one's own, with the :class:`Key`
it is signed with, at the instant its :data:`Clock` tells, and answers
what is :class:`Verified`; :meth:`Verified.once` accepts it once, asking
the caller's :class:`Seen` store whether it has seen it, and
:meth:`Verified.release` forgets one whose handling failed. How far its
signed time may be from that instant, and how many signatures it may
carry, are the caller's to narrow, within :data:`MOST_TOLERANCE` and
:data:`MOST_SIGNATURES`. :func:`verify_token` checks a token pushed to the
caller, such as Google's, :func:`check_id_token` an ID token against the
:class:`IdTokenRules` the caller states, :func:`check_bot_framework` the
token Microsoft's Bot Framework sends with an activity under the
framework's rules, :func:`bot_framework_endorsement` names the keys of the
framework's set endorsed for a channel and those passed over, and
:func:`sign` writes the headers that sign a delivery. A
refusal is :class:`Refused`, by a :class:`Reason` every language shares.

Every check reads the time through the ``clock`` it is handed, a
:data:`Clock`, which it asks once, before the engine is: the host's where
none is given, so a test or a queue judges a delivery at the time it
chooses.

A key is held as a :class:`~lunarlight.secret.Secret`, so nothing prints
it.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass
from datetime import UTC, datetime
from enum import Enum, StrEnum
from typing import Any, Final, NamedTuple, Protocol, TypeAlias, final

import lunarlight_native
from lunarlight.secret import HoldsSecret, Secret, instant
from lunarlight_native import Failed, Failure, Fault, Refusal, shown, whole
from lunarlight_native import _native as native

__all__ = [
    "MOST_SIGNATURES",
    "MOST_TOLERANCE",
    "UNASKED",
    "VENDORS",
    "VERSION",
    "Clock",
    "Endorsement",
    "IdToken",
    "IdTokenRules",
    "Key",
    "PrivateKey",
    "Reason",
    "Refused",
    "Scheme",
    "Screened",
    "Seen",
    "Timing",
    "Unasked",
    "Unsigned",
    "Verified",
    "bot_framework_endorsement",
    "check_bot_framework",
    "check_id_token",
    "check_jwks",
    "is_token_algorithm",
    "screen_id_token",
    "sign",
    "verify",
    "verify_token",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("webhook", VERSION)

VENDORS: Final[tuple[str, ...]] = tuple(json.loads(native.webhook_vendors()))
"""The vendors whose schemes the engine knows, by name: asked of the engine
once, as the package is read, and kept, so the list is the catalogue's
whatever vendor a build adds."""

MOST_SIGNATURES: Final = 16
"""The most signatures of one delivery that are tried, and the most a
caller may let one carry."""

MOST_TOLERANCE: Final = 1200
"""The most seconds a caller may let a signed time differ from now, to
either side: twenty minutes."""


class Reason(StrEnum):
    """Why a delivery or a token is refused, by the name every language
    shares."""

    MISSING = "missing"
    """the delivery carries no {what}"""
    REPEATED = "repeated"
    """the delivery carries {what} more than once"""
    MALFORMED = "malformed"
    """the delivery's {what} is not in its form"""
    WRONG_SIGNATURE = "wrong_signature"
    """no key verifies the delivery"""
    OUTSIDE_TOLERANCE = "outside_tolerance"
    """the delivery's time is not accepted: it {timing}"""
    REPLAYED = "replayed"
    """the delivery was accepted before"""
    UNIDENTIFIED = "unidentified"
    """nothing signed in the delivery says which delivery it is"""
    UNKEPT = "unkept"
    """whether the delivery was accepted before could not be kept: {reason}"""
    NO_KEY = "no_key"
    """there is no key to verify the delivery with"""
    UNUSABLE_KEY = "unusable_key"
    """a key is not written the way this vendor writes its keys"""
    UNKNOWN_KEY = "unknown_key"
    """the delivery names a key that is not known here"""
    UNADDRESSED = "unaddressed"
    """the vendor signs the address it sends to, which was not given"""
    ALGORITHM = "algorithm"
    """the token is signed with an algorithm that is not accepted"""
    CRITICAL = "critical"
    """the token marks a member of its header as critical, an extension that is not understood"""
    UNFIT_KEY = "unfit_key"
    """the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take"""
    WRONG_ISSUER = "wrong_issuer"
    """the token was issued by someone else"""
    WRONG_AUDIENCE = "wrong_audience"
    """the token was issued for someone else"""
    WRONG_ACCOUNT = "wrong_account"
    """the token was issued to another account"""
    WRONG_NONCE = "wrong_nonce"
    """the token was issued for another sign-in"""
    STALE_SIGN_IN = "stale_sign_in"
    """the token says the user signed in longer ago than is accepted"""
    WRONG_CLAIM = "wrong_claim"
    """the token carries no accepted value of the claim {what}"""


class Timing(StrEnum):
    """Which time of a delivery or a token is not accepted."""

    EXPIRED = "expired"
    """It was signed too long ago, or has expired."""
    NOT_YET = "not_yet"
    """It is not valid yet."""
    ISSUED_AHEAD = "issued_ahead"
    """It was signed or issued ahead of this clock."""
    BACKWARD = "backward"
    """It expires before it was issued."""
    TOO_LONG = "too_long"
    """It is valid for longer than is accepted."""
    NO_EXPIRY = "no_expiry"
    """It says no time it expires."""
    NO_ISSUE = "no_issue"
    """It says no time it was issued."""
    NOT_WHOLE = "not_whole"
    """It says a time that is not a whole number of seconds from 1970."""


class Refused(Refusal):
    """A delivery or a token that is not accepted, by its :attr:`reason`;
    :attr:`what` names the header or the claim it is about, or what the
    store said where a delivery could not be kept, and :attr:`timing` which
    time is not accepted. The message is the engine's, and quotes no key and
    no signature. Its ``kind`` is the reason's name, which every language
    shares."""

    def __init__(self, reason: Reason, message: str, what: str | None = None, timing: Timing | None = None) -> None:
        super().__init__(str(reason), message)
        self.reason = reason
        self.what = what
        self.timing = timing


class Unsigned(Refusal):
    """A delivery that is not signed: by its ``kind``, ``presented`` for a
    scheme that is a token presented rather than a signature, ``wrong_key``
    or ``unusable_key`` for a key the scheme does not sign with, and
    ``unaddressed`` where the scheme signs an address that was not given."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


def _refusal(said: Failed) -> Refused:
    timing = said.detail.get("timing")
    what = said.detail.get("what")
    return Refused(
        Reason(said.kind),
        said.message,
        None if what is None else str(what),
        None if timing is None else Timing(timing),
    )


_REFUSALS: Final[Mapping[str, Callable[[Failed], Refused]]] = {reason.value: _refusal for reason in Reason}


def _refused(failure: Failure) -> Refused | Fault | ValueError:
    return lunarlight_native.error(failure, _REFUSALS)


def _unsigned(failure: Failure) -> Unsigned | Fault | ValueError:
    return lunarlight_native.error(failure, {}, default=lambda said: Unsigned(said.kind, said.message))


def _instant(moment: datetime | str) -> str:
    """An instant as the engine reads one, RFC 3339: a ``datetime`` with
    its offset from UTC, refused without one as
    :func:`~lunarlight.secret.instant` refuses it, or the text of one,
    which keeps a precision past the microsecond."""
    if isinstance(moment, str):
        return moment
    return instant(moment).isoformat()


Clock: TypeAlias = Callable[[], datetime | str]
"""What a check reads the time from: called with nothing, it answers the
instant it is, a ``datetime`` with its offset from UTC or the RFC 3339
text of one, which keeps a precision past the microsecond."""


def _now() -> datetime:
    """The host's clock, which a check reads where it is handed none."""
    return datetime.now(UTC)


def _told(clock: Clock) -> str:
    """The instant ``clock`` tells, as the engine reads one. Every check
    calls this once, so that one check judges every time it holds by one
    instant."""
    return _instant(clock())


def _read_instant(text: str | None) -> datetime | None:
    return None if text is None else datetime.fromisoformat(text)


@final
class Key(HoldsSecret):
    """A shared key a delivery is signed with, as its vendor writes its keys,
    with the ``id`` a scheme that names its keys gives it."""

    __slots__ = ("_id",)

    _id: str | None

    def __init__(self, secret: Secret, id: str | None = None) -> None:
        super().__init__(secret)
        object.__setattr__(self, "_id", id)

    @property
    def id(self) -> str | None:
        """What the scheme names the key by, where it names one."""
        return self._id

    def _written(self, secrets: list[Secret]) -> dict[str, Any]:
        written: dict[str, Any] = {"secret": _lent(self._expose_secret(), secrets)}
        if self._id is not None:
            written["id"] = self._id
        return written


@final
class PrivateKey(HoldsSecret):
    """The PEM of a private key a delivery is signed with, for a scheme that
    signs with one, with the ``id`` the scheme names it by."""

    __slots__ = ("_id",)

    _id: str | None

    def __init__(self, pem: Secret, id: str | None = None) -> None:
        super().__init__(pem)
        object.__setattr__(self, "_id", id)

    @property
    def id(self) -> str | None:
        """What the scheme names the key by, where it names one."""
        return self._id

    def _written(self, secrets: list[Secret]) -> dict[str, Any]:
        written: dict[str, Any] = {"pem": _lent(self._expose_secret(), secrets)}
        if self._id is not None:
            written["id"] = self._id
        return written


@final
class Scheme:
    """A scheme of one's own, for a sender no vendor of :data:`VENDORS`
    describes."""

    __slots__ = ("_written",)

    _written: dict[str, Any]

    def __init__(self) -> None:
        raise TypeError("a Scheme is made with Scheme.body, Scheme.stamped or Scheme.token")

    @classmethod
    def _of(cls, written: dict[str, Any]) -> Scheme:
        scheme = cls.__new__(cls)
        scheme._written = written
        return scheme

    @classmethod
    def body(cls, header: str, prefix: str, hash: str, encoding: str) -> Scheme:
        """An HMAC of the body in ``header``, after ``prefix``, with ``hash``,
        ``sha1`` or ``sha256``, written in ``encoding``, ``hex`` or
        ``base64``."""
        return cls._of({"kind": "body", "header": header, "prefix": prefix, "hash": hash, "encoding": encoding})

    @classmethod
    def stamped(cls, header: str, label: str | None = None) -> Scheme:
        """A signed time and signatures in ``header``, as ``t=…,v1=…``, its
        signatures named ``label``, or ``v1`` where it is left out."""
        written: dict[str, Any] = {"kind": "stamped", "header": header}
        if label is not None:
            written["label"] = label
        return cls._of(written)

    @classmethod
    def token(cls, header: str) -> Scheme:
        """A token presented in ``header``, compared with the key."""
        return cls._of({"kind": "token", "header": header})

    @shown
    def __repr__(self) -> str:
        return f"Scheme({self._written!r})"


class Seen(Protocol):
    """The caller's store of the deliveries it accepted."""

    def insert(self, id: str, until: datetime) -> bool:
        """Remembers ``id`` until ``until``, and answers whether it is new:
        ``False`` where it was held already. Looking and remembering are one
        step, such as an insert that a unique key refuses: with two, two
        copies that arrive together are both new. A store that fails raises,
        and the delivery is refused as ``unkept``."""
        ...

    def release(self, id: str) -> None:
        """Forgets ``id``, so that the next delivery that carries it is new:
        one whose handling failed, which its sender sends again. An id it
        does not hold is forgotten already. A store that fails raises."""
        ...


@final
class Verified:
    """A delivery that is its vendor's: the ``scheme`` it was checked under,
    what proved it, ``signed`` or ``presented``, the delivery's ``id`` where
    something signed says which it is, the instant ``until`` which its
    signed time is accepted, the id of the ``key`` that held, and the
    ``digest`` of the body it was checked with, which a reader holds what it
    reads to."""

    __slots__ = ("_native", "_proven")

    _native: native.Verified
    _proven: dict[str, Any]

    def __init__(self) -> None:
        raise TypeError("a delivery is Verified by verify")

    @classmethod
    def _of(cls, held: native.Verified) -> Verified:
        verified = cls.__new__(cls)
        verified._native = held
        verified._proven = json.loads(held.proven())
        return verified

    @property
    def scheme(self) -> str:
        """The name of the scheme it was checked under: a vendor's of
        :data:`VENDORS`, the header of a :class:`Scheme` of one's own, or
        ``openid`` for a token. A reader that takes one service's deliveries
        alone asks it: a delivery whose proof was presented names no id, and
        nothing else tells one service's credential from another's."""
        return str(self._proven["scheme"])

    @property
    def proof(self) -> str:
        """What proved it: ``signed`` or ``presented``."""
        return str(self._proven["proof"])

    @property
    def id(self) -> str | None:
        """Which delivery it is, where something signed says so."""
        found = self._proven["id"]
        return None if found is None else str(found)

    @property
    def until(self) -> datetime | None:
        """Until when its signed time is accepted, or ``None`` where nothing
        signed a time."""
        return _read_instant(self._proven["until"])

    @property
    def key(self) -> str | None:
        """The id of the key that held, or ``None`` where it has none. An
        application that takes one service's deliveries for several of its
        accounts tells them apart by it."""
        found = self._proven["key"]
        return None if found is None else str(found)

    @property
    def digest(self) -> str | None:
        """The SHA-256 of the body it was checked with, in lower-case hex, or
        ``None`` for a token, which covers no body. A reader holds the bytes
        it reads to it, so that what it reads is what was checked."""
        found = self._proven["digest"]
        return None if found is None else str(found)

    @shown
    def __repr__(self) -> str:
        return f"Verified(scheme={self.scheme!r}, proof={self.proof!r}, id={self.id!r})"

    def once(self, seen: Seen, until: datetime | str) -> Verified:
        """The delivery, unless ``seen`` was told of it before. It is
        remembered until ``until``, and never for less long than its signed
        time is accepted.

        :raises Refused: ``replayed`` where the store held it,
            ``unidentified`` where nothing says which delivery it is, and
            ``unkept`` where the store failed, from what it raised.
        """

        def insert(question: dict[str, Any]) -> bool:
            return bool(seen.insert(str(question["id"]), datetime.fromisoformat(question["until"])))

        done = _stored(lambda: self._native.once(_instant(until)), insert)
        assert isinstance(done, native.Verified)
        return Verified._of(done)

    def release(self, seen: Seen) -> None:
        """Forgets the delivery in ``seen``, which :meth:`once` remembered,
        so that its sender's next attempt is accepted: for a delivery whose
        handling failed before anything it did was kept. One that names no
        id was never remembered, and ``seen`` is asked nothing.

        :raises Refused: ``unkept`` where the store failed, from what it
            raised. The delivery may still be remembered.
        """

        def forget(question: dict[str, Any]) -> None:
            seen.release(str(question["id"]))

        _stored(self._native.release, forget)


def _stored(start: Callable[[], Any], call: Callable[[dict[str, Any]], Any]) -> Any:
    """What the question loop ``start`` begins comes to, each question of
    the store answered with what ``call``, the store's own call, returns.
    A store that raises is answered ``unkept``, and what it said is never
    quoted: the refusal is raised from it.

    :raises Refused: as the module refuses.
    """
    failed: list[BaseException] = []

    def answer(question: dict[str, Any]) -> dict[str, Any]:
        try:
            return {"ok": call(question)}
        except Exception as error:  # noqa: BLE001 - what a store says of its failure is never quoted
            failed.append(error)
            return {"error": "unkept"}

    try:
        return lunarlight_native.asked(start(), answer)
    except Failure as failure:
        raise _refused(failure) from (failed[0] if failed else None)


def _lent(secret: Secret, secrets: list[Secret]) -> int:
    """The place of ``secret`` in ``secrets``, to which it is added: how a
    request names a credential, which is handed to the module beside it and
    never written into its JSON."""
    secrets.append(secret)
    return len(secrets) - 1


def _exposed(secrets: list[Secret]) -> list[bytes]:
    """The value of each of ``secrets`` as bytes, a key that is no text as
    the bytes it is, for the module and nothing else. It
    is called where the module is, so that no value is a local of a frame,
    which a traceback that shows them would show."""
    return [secret.expose_bytes() for secret in secrets]


def _headers(headers: Iterable[tuple[str, str]], secrets: list[Secret]) -> list[list[Any]]:
    """``headers`` as the module reads them, but the value of an
    ``Authorization`` header, a credential, which is added to ``secrets``
    and written as the piece that names its place."""
    return [
        [str(name), [{"secret": _lent(Secret(whole(str(value))), secrets)}]]
        if str(name).lower() == "authorization"
        else [str(name), str(value)]
        for name, value in headers
    ]


def verify(
    *,
    body: bytes,
    headers: Iterable[tuple[str, str]],
    keys: Iterable[Key],
    clock: Clock = _now,
    vendor: str | None = None,
    scheme: Scheme | None = None,
    method: str | None = None,
    url: str | None = None,
    tolerance: float | None = None,
    most_signatures: float | None = None,
) -> Verified:
    """The delivery whose ``body`` and ``headers`` arrived, verified by the
    scheme of ``vendor`` or ``scheme`` with one of ``keys`` at the instant
    ``clock`` tells, the host's where it is left out. ``method`` and
    ``url`` are what the delivery was sent to, for a vendor that signs them
    too.

    ``tolerance`` is how many whole seconds a signed time is accepted from
    that instant in place of the scheme's own, from none to
    :data:`MOST_TOLERANCE`: one below none is none and one past the bound
    is the bound. ``most_signatures`` refuses a delivery that carries more
    signatures than it as ``malformed``, before any is checked, from one to
    :data:`MOST_SIGNATURES`; without it the first sixteen are tried and the
    rest passed over. Each is a number, taken whole with its fraction
    dropped, and one outside its bounds, however far, as the nearer end.

    :raises Refused: where the delivery is not its vendor's.
    """
    secrets: list[Secret] = []
    request: dict[str, Any] = {
        "headers": _headers(headers, secrets),
        "keys": [key._written(secrets) for key in keys],
        "now": _told(clock),
    }
    if vendor is not None:
        request["vendor"] = vendor
    if scheme is not None:
        request["scheme"] = scheme._written
    if method is not None:
        request["method"] = method
    if url is not None:
        request["url"] = url
    if tolerance is not None:
        request["tolerance"] = tolerance
    if most_signatures is not None:
        request["most_signatures"] = most_signatures
    try:
        return Verified._of(native.webhook_verify(json.dumps(request), bytes(body), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None


def _jwks(jwks: Mapping[str, Any] | str | bytes) -> Any:
    if isinstance(jwks, bytes):
        return json.loads(jwks)
    if isinstance(jwks, str):
        return json.loads(jwks)
    return dict(jwks)


def verify_token(
    *,
    headers: Iterable[tuple[str, str]],
    jwks: Mapping[str, Any] | str | bytes,
    audience: str,
    email: str,
    clock: Clock = _now,
    issuers: Iterable[str] | None = None,
) -> Verified:
    """A token pushed to the caller, in its ``Authorization`` header, checked
    with the issuer's keys ``jwks`` as it publishes them, for ``audience``
    and the account ``email``, at the instant ``clock`` tells, the host's
    where it is left out. ``issuers`` are the names the issuer calls itself
    by, Google's where it is left out.

    :raises Refused: where the token is not accepted.
    """
    secrets: list[Secret] = []
    request: dict[str, Any] = {
        "headers": _headers(headers, secrets),
        "jwks": _jwks(jwks),
        "audience": audience,
        "email": email,
        "now": _told(clock),
    }
    if issuers is not None:
        request["issuers"] = list(issuers)
    try:
        return Verified._of(native.webhook_verify_token(json.dumps(request), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None


def check_jwks(jwks: Mapping[str, Any] | str | bytes) -> None:
    """Checks an issuer's keys where they are read, before they are used.

    :raises Refused: where they cannot be used.
    """
    if isinstance(jwks, bytes):
        written = jwks
    elif isinstance(jwks, str):
        written = jwks.encode()
    else:
        written = json.dumps(dict(jwks)).encode()
    try:
        native.webhook_check_jwks(written)
    except Failure as failure:
        raise _refused(failure) from None


def _carried(name: str) -> Any:
    found = getattr(native, name, None)
    if found is None:
        raise NotImplementedError(f"this build of lunarlight-native carries no {name}")
    return found


def is_token_algorithm(name: str) -> bool:
    """Whether ``name`` names an algorithm an ID token is checked with, as
    JWS names it."""
    answered: bool = _carried("webhook_is_token_algorithm")(name)
    return answered


class Screened(NamedTuple):
    """A token the screen passed: its ``issuer``, and the ``key_id`` it names,
    or ``None``. Nothing is proven until it is checked whole."""

    issuer: str
    key_id: str | None


@final
class IdToken:
    """An ID token that was checked. What it says is asked for, and never
    shown."""

    __slots__ = ("_native", "_said")

    _native: native.IdToken
    _said: dict[str, Any]

    def __init__(self) -> None:
        raise TypeError("an IdToken is made by check_id_token or check_bot_framework")

    @classmethod
    def _of(cls, held: Any) -> IdToken:
        token = cls.__new__(cls)
        token._native = held
        token._said = json.loads(held.said())
        return token

    @property
    def issuer(self) -> str:
        """Who issued it."""
        return str(self._said["issuer"])

    @property
    def subject(self) -> str | None:
        """Whom it is about, or ``None`` where a bearer token names none."""
        found = self._said["subject"]
        return None if found is None else str(found)

    @property
    def verified(self) -> Verified:
        """What was proven, which :meth:`Verified.once` accepts once."""
        return Verified._of(self._native.verified())

    def claim(self, name: str) -> str | None:
        """Its claim ``name`` as text, where it carries one a pattern reads."""
        found: str | None = self._native.claim(name)
        return found

    @shown
    def __repr__(self) -> str:
        return f"IdToken(issuer={self.issuer!r}, subject={self.subject!r})"


def _held(value: str | Secret) -> Secret:
    return value if isinstance(value, Secret) else Secret(whole(value))


class Unasked(Enum):
    """What a rule of :class:`IdTokenRules` is that is left out."""

    UNASKED = "unasked"

    def __repr__(self) -> str:
        return self.name


UNASKED: Final = Unasked.UNASKED


@final
@dataclass(frozen=True, kw_only=True)
class IdTokenRules:
    """What an ID token is held to: one of ``issuers`` issued it for one of
    ``audiences``. ``profile`` is ``id_token``, or ``jwt`` for a bearer
    token that need not name ``sub`` or ``iat``; a rule left out is the
    engine's own; the durations are whole seconds; ``claims`` holds each
    claim named to a pattern. A rule that narrows what is accepted is left
    out or has a value: ``None`` raises, as a nonce a session has lost would
    otherwise be one that is not asked for. The access token and the code issued with the
    token are credentials, held as secrets, so nothing prints them. The
    rules name no time: a check reads it from its clock, so one set of
    rules holds every token."""

    issuers: Sequence[str]
    audiences: Sequence[str]
    profile: str | None = None
    party: str | Unasked = UNASKED
    nonce: str | Unasked = UNASKED
    access_token: Secret | Unasked = UNASKED
    code: Secret | Unasked = UNASKED
    require_hashes: bool = False
    algorithms: Sequence[str] | None = None
    leeway: int | None = None
    max_age: int | Unasked = UNASKED
    lifetime: int | Unasked = UNASKED
    fewest_rsa_bits: int | None = None
    claims: Mapping[str, str] | Unasked = UNASKED

    def __post_init__(self) -> None:
        for name in _NARROWING:
            if getattr(self, name) is None:
                raise TypeError(f"{name} is None: a rule is left out, or has a value")


_NARROWING: Final = ("party", "nonce", "access_token", "code", "require_hashes", "max_age", "lifetime", "claims")
"""The rules a token is refused by where they are stated, and by nothing where
they are not."""


def _presented(token: str | Secret, rules: IdTokenRules, clock: Clock, secrets: list[Secret]) -> dict[str, Any]:
    """What a check or a screen hands the module: the token, the instant
    ``clock`` tells, and what the token is held to that was issued with it,
    each added to ``secrets`` and named by its place."""
    presented: dict[str, Any] = {
        "token": _lent(_held(token), secrets),
        "issuers": list(rules.issuers),
        "audiences": list(rules.audiences),
        "now": _told(clock),
    }
    for name, value in (("nonce", rules.nonce), ("access_token", rules.access_token), ("code", rules.code)):
        if not isinstance(value, Unasked):
            presented[name] = _lent(_held(value), secrets)
    stated: dict[str, Any] = {
        "profile": rules.profile,
        "party": rules.party,
        "require_hashes": rules.require_hashes,
        "algorithms": None if rules.algorithms is None else list(rules.algorithms),
        "leeway": rules.leeway,
        "max_age": rules.max_age,
        "lifetime": rules.lifetime,
        "fewest_rsa_bits": rules.fewest_rsa_bits,
        "claims": UNASKED if isinstance(rules.claims, Unasked) else dict(rules.claims),
    }
    presented.update((name, value) for name, value in stated.items() if value is not None and value is not UNASKED)
    return presented


def check_id_token(
    token: str | Secret,
    *,
    jwks: Mapping[str, Any] | str | bytes | None,
    rules: IdTokenRules,
    clock: Clock = _now,
) -> IdToken:
    """The ID token ``token``, checked with the issuer's keys ``jwks``
    against ``rules`` at the instant ``clock`` tells, the host's where it
    is left out.

    :raises Refused: where the token is not accepted.
    """
    secrets: list[Secret] = []
    presented = _presented(token, rules, clock, secrets)
    if jwks is not None:
        presented["jwks"] = _jwks(jwks)
    try:
        return IdToken._of(_carried("webhook_check_id_token")(json.dumps(presented), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None


def screen_id_token(token: str | Secret, *, rules: IdTokenRules, clock: Clock = _now) -> Screened:
    """The ID token ``token`` held to ``rules`` with no key, at the instant
    ``clock`` tells, as :func:`check_id_token` holds it, for a caller that
    fetches the issuer's keys for each token: the issuer and the key it
    names. Nothing is proven: a token the screen passes is checked whole,
    its signature first.

    :raises Refused: where the token is not accepted.
    """
    secrets: list[Secret] = []
    presented = _presented(token, rules, clock, secrets)
    try:
        screened = json.loads(_carried("webhook_screen_id_token")(json.dumps(presented), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None
    return Screened(screened["issuer"], screened["key_id"])


def check_bot_framework(
    *,
    headers: Iterable[tuple[str, str]],
    jwks: Mapping[str, Any] | str | bytes | None,
    app_id: str,
    channel: str,
    clock: Clock = _now,
    cloud: str | None = None,
) -> IdToken:
    """The token the Bot Framework sent in the ``Authorization`` header of an
    activity a channel posted to the bot ``app_id``, checked with the keys of
    the framework's set ``jwks``, as it publishes them, endorsed for
    ``channel``, such as ``msteams``, under the rules of ``cloud``:
    ``public``, where it is left out, or ``us_government``, at the instant
    ``clock`` tells, the host's where it is left out. Its
    ``serviceurl`` claim, in lower case as the Bot Connector writes it, names
    the service the activity is answered through, which the activity names
    too, as its ``serviceUrl``, and the caller holds the one to the other.
    The token is sent with every activity while it lasts, about an hour, so
    it says nothing of which activity this is: one the Connector sends again
    is told by the activity's own ``id``. That refuses no replay, as nothing
    signs the body: whoever has seen the token writes any ``id`` they like
    for as long as it lasts.

    :raises Refused: where the token is not accepted.
    """
    secrets: list[Secret] = []
    request: dict[str, Any] = {
        "headers": _headers(headers, secrets),
        "jwks": None if jwks is None else _jwks(jwks),
        "app_id": app_id,
        "channel": channel,
        "now": _told(clock),
    }
    if cloud is not None:
        request["cloud"] = cloud
    try:
        return IdToken._of(_carried("webhook_check_bot_framework")(json.dumps(request), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None


class Endorsement(NamedTuple):
    """The keys of the Bot Framework's set endorsed for a channel, by their
    ids as they were read, ``None`` for one that names none, and the ids of
    the keys it publishes for other channels alone, each once and none that
    an endorsed key names too."""

    endorsed: tuple[str | None, ...]
    passed_over: tuple[str, ...]

    def passes_over(self, key_id: str) -> bool:
        """Whether ``key_id`` names a key the set publishes for other
        channels alone: a token that names one, as :func:`screen_id_token`
        reads its ``key_id``, is refused as ``unknown_key`` for the channel,
        and is not the sign to fetch the set again."""
        return key_id in self.passed_over


def bot_framework_endorsement(jwks: Mapping[str, Any] | str | bytes, channel: str) -> Endorsement:
    """The keys of the Bot Framework's set ``jwks``, as it publishes them,
    endorsed for ``channel``, such as ``msteams``, which
    :func:`check_bot_framework` checks a token with, and the ids of those it
    passes over, so a caller tells a token signed by a key the framework
    does not publish from one signed by a key it publishes for another
    channel.

    :raises Refused: ``unusable_key`` where the set is not one.
    """
    if isinstance(jwks, bytes):
        written = jwks
    elif isinstance(jwks, str):
        written = jwks.encode()
    else:
        written = json.dumps(dict(jwks)).encode()
    try:
        named = json.loads(_carried("webhook_bot_framework_endorsement")(written, channel))
    except Failure as failure:
        raise _refused(failure) from None
    return Endorsement(tuple(named["endorsed"]), tuple(named["passed_over"]))


def sign(
    *,
    body: bytes,
    key: Key | PrivateKey,
    at: datetime | str,
    vendor: str | None = None,
    scheme: Scheme | None = None,
    id: str | None = None,
    method: str | None = None,
    url: str | None = None,
) -> list[tuple[str, str]]:
    """The headers that sign a delivery of ``body`` at ``at`` as the scheme
    of ``vendor`` or ``scheme`` signs one, with ``key``. ``id`` is the
    delivery's own, for a scheme that signs one, and ``method`` and ``url``
    what it is sent to, for a scheme that signs them.

    :raises Unsigned: where the scheme does not sign with ``key``, or
        signs nothing.
    """
    secrets: list[Secret] = []
    request: dict[str, Any] = {"key": key._written(secrets), "at": _instant(at)}
    for name, value in (("vendor", vendor), ("id", id), ("method", method), ("url", url)):
        if value is not None:
            request[name] = value
    if scheme is not None:
        request["scheme"] = scheme._written
    try:
        written = json.loads(_carried("webhook_sign")(json.dumps(request), bytes(body), _exposed(secrets)))
    except Failure as failure:
        raise _unsigned(failure) from None
    return [(name, value) for name, value in written]
