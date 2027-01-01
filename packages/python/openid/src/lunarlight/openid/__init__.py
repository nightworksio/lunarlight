"""Checking an OpenID Connect ID token, or a bearer token, against the
rules a caller states, with the engine of the Rust crate
``lunarlight-openid``, reached through ``lunarlight-native``.

:func:`check` holds a token to the :class:`Rules` the caller states with
the issuer's keys, at the instant its :data:`Clock` tells, and answers the
:class:`IdToken` it is: who issued it, whom it is about, its claims, and
its :attr:`~IdToken.id` and :attr:`~IdToken.until`, which a caller that
takes each token once keeps it by. :func:`screen` holds it to them with no
key, for a caller that fetches the issuer's keys for each token, and
:func:`is_algorithm` names the algorithms a token is checked with. A
refusal is :class:`Refused`, by a :class:`Reason` every language shares.

Every check reads the time through the ``clock`` it is handed, which it
asks once, before the engine is: the host's where none is given, so a test
or a queue judges a token at the time it chooses.

The token, and the access token and the code issued with it, are held as
:class:`~lunarlight.secret.Secret`, so nothing prints them.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from datetime import UTC, datetime
from enum import Enum, StrEnum
from typing import Any, Final, NamedTuple, TypeAlias, final

import lunarlight_native
from lunarlight.secret import Secret, instant
from lunarlight_native import Failed, Failure, Fault, Refusal, shown, whole
from lunarlight_native import _native as native

__all__ = [
    "UNASKED",
    "VERSION",
    "Clock",
    "IdToken",
    "Reason",
    "Refused",
    "Rules",
    "Screened",
    "Timing",
    "Unasked",
    "check",
    "is_algorithm",
    "screen",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("openid", VERSION)


class Reason(StrEnum):
    """Why a token is refused, by the name every language shares."""

    MALFORMED = "malformed"
    """the {what} is not in its form"""
    WRONG_SIGNATURE = "wrong_signature"
    """no key verifies the token"""
    OUTSIDE_TOLERANCE = "outside_tolerance"
    """the token's time is not accepted: it {timing}"""
    UNUSABLE_KEY = "unusable_key"
    """a key is not written the way the issuer's keys are written"""
    UNKNOWN_KEY = "unknown_key"
    """the token names a key that is not known here"""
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
    WRONG_NONCE = "wrong_nonce"
    """the token was issued for another sign-in"""
    STALE_SIGN_IN = "stale_sign_in"
    """the token says the user signed in longer ago than is accepted"""
    WRONG_CLAIM = "wrong_claim"
    """the token carries no accepted value of the claim {what}"""


class Timing(StrEnum):
    """Which time of a token is not accepted."""

    EXPIRED = "expired"
    """It has expired."""
    NOT_YET = "not_yet"
    """It is not valid yet."""
    ISSUED_AHEAD = "issued_ahead"
    """It was issued ahead of this clock."""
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
    """A token that is not accepted, by its :attr:`reason`; :attr:`what`
    names the part or the claim it is about, and :attr:`timing` which time
    is not accepted. The message is the engine's, and quotes no token and
    no credential. Its ``kind`` is the reason's name, which every language
    shares."""

    def __init__(self, reason: Reason, message: str, what: str | None = None, timing: Timing | None = None) -> None:
        super().__init__(str(reason), message)
        self.reason = reason
        self.what = what
        self.timing = timing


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


Clock: TypeAlias = Callable[[], datetime | str]
"""What a check reads the time from: called with nothing, it answers the
instant it is, a ``datetime`` with its offset from UTC or the RFC 3339
text of one, which keeps a precision past the microsecond."""


def _now() -> datetime:
    """The host's clock, which a check reads where it is handed none."""
    return datetime.now(UTC)


def _told(clock: Clock) -> str:
    """The instant ``clock`` tells, as the engine reads one, RFC 3339: a
    ``datetime`` with its offset from UTC, refused without one as
    :func:`~lunarlight.secret.instant` refuses it, or the text of one.
    Every check calls this once, so that one check judges every time it
    holds by one instant."""
    moment = clock()
    if isinstance(moment, str):
        return moment
    return instant(moment).isoformat()


def is_algorithm(name: str) -> bool:
    """Whether ``name`` names an algorithm a token is checked with, as JWS
    names it."""
    answered: bool = native.openid_is_algorithm(name)
    return answered


class Screened(NamedTuple):
    """A token the screen passed: its ``issuer``, and the ``key_id`` it names,
    or ``None``. Nothing is proven until it is checked whole."""

    issuer: str
    key_id: str | None


@final
class IdToken:
    """A token that was checked. What it says is asked for, and never
    shown."""

    __slots__ = ("_id", "_native", "_said", "_until")

    _native: native.IdToken
    _said: dict[str, Any]
    _id: str
    _until: datetime

    def __init__(self) -> None:
        raise TypeError("an IdToken is made by check")

    @classmethod
    def _of(cls, held: native.IdToken) -> IdToken:
        """The token the engine's handle ``held`` is, for this package and
        the kit's own, whose checks answer one."""
        token = cls.__new__(cls)
        token._native = held
        token._said = json.loads(held.said())
        token._id = held.id()
        token._until = datetime.fromisoformat(held.until())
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
    def id(self) -> str:
        """Which token it is, ``openid:`` and the SHA-256 of what it signs in
        hex: a caller that takes each token once keeps it."""
        return self._id

    @property
    def until(self) -> datetime:
        """The last instant it is accepted, until which a caller that takes
        each token once keeps its :attr:`id`."""
        return self._until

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
    """What a rule of :class:`Rules` is that is left out."""

    UNASKED = "unasked"

    def __repr__(self) -> str:
        return self.name


UNASKED: Final = Unasked.UNASKED


@final
@dataclass(frozen=True, slots=True, kw_only=True)
class Rules:
    """What a token is held to: one of ``issuers`` issued it for one of
    ``audiences``. ``profile`` is ``id_token``, or ``jwt`` for a bearer
    token that need not name ``sub`` or ``iat``; a rule left out is the
    engine's own; the durations are whole seconds; ``claims`` holds each
    claim named to a pattern. A rule that narrows what is accepted is left
    out or has a value: ``None`` raises, as a nonce a session has lost
    would otherwise be one that is not asked for. The access token and the
    code issued with the token are credentials, held as secrets, so nothing
    prints them. The rules name no time: a check reads it from its clock,
    so one set of rules holds every token."""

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


def _lent(secret: Secret, secrets: list[Secret]) -> int:
    """The place of ``secret`` in ``secrets``, to which it is added: how a
    request names a credential, which is handed to the module beside it and
    never written into its JSON."""
    secrets.append(secret)
    return len(secrets) - 1


def _exposed(secrets: list[Secret]) -> list[bytes]:
    """The value of each of ``secrets`` as bytes, for the module and nothing
    else. It is called where the module is, so that no value is a local of a
    frame, which a traceback that shows them would show."""
    return [secret.expose_bytes() for secret in secrets]


def _presented(token: Secret, rules: Rules, clock: Clock, secrets: list[Secret]) -> dict[str, Any]:
    """What a check or a screen hands the module: the token, the instant
    ``clock`` tells, and what the token is held to that was issued with it,
    each added to ``secrets`` and named by its place."""
    presented: dict[str, Any] = {
        "token": _lent(token, secrets),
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
    presented.update((name, value) for name, value in stated.items() if not isinstance(value, Unasked | None))
    return presented


def _keys(jwks: Mapping[str, Any] | str | bytes) -> Any:
    """The issuer's keys as the module reads them: an object, or the JSON
    text or bytes of one."""
    if isinstance(jwks, str | bytes):
        return json.loads(jwks)
    return dict(jwks)


def check(
    token: str | Secret,
    *,
    jwks: Mapping[str, Any] | str | bytes | None,
    rules: Rules,
    clock: Clock = _now,
) -> IdToken:
    """The token ``token``, checked with the issuer's keys ``jwks`` against
    ``rules`` at the instant ``clock`` tells, the host's where it is left
    out. Keys that are ``None`` are refused as ``unusable_key``.

    :raises Refused: where the token is not accepted.
    """
    # Held before anything can raise: a token handed as a text is a
    # credential, which a traceback that shows this frame would show.
    token = _held(token)
    secrets: list[Secret] = []
    presented = _presented(token, rules, clock, secrets)
    if jwks is not None:
        presented["jwks"] = _keys(jwks)
    try:
        return IdToken._of(native.openid_check(json.dumps(presented), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None


def screen(token: str | Secret, *, rules: Rules, clock: Clock = _now) -> Screened:
    """The token ``token`` held to ``rules`` with no key, at the instant
    ``clock`` tells, as :func:`check` holds it, for a caller that fetches
    the issuer's keys for each token: the issuer and the key it names.
    Nothing is proven: a token the screen passes is checked whole, its
    signature first.

    :raises Refused: where the token is not accepted.
    """
    # Held before anything can raise, as a check holds it.
    token = _held(token)
    secrets: list[Secret] = []
    presented = _presented(token, rules, clock, secrets)
    try:
        screened = json.loads(native.openid_screen(json.dumps(presented), _exposed(secrets)))
    except Failure as failure:
        raise _refused(failure) from None
    return Screened(screened["issuer"], screened["key_id"])
