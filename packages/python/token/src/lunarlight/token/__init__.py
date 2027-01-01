"""Short signed tokens for a purpose, a token of random bytes alone and its
hash, one-time codes and TOTP codes, with the engine of the Rust crate
``lunarlight-token``, reached through ``lunarlight-native``.

:func:`mint` signs a token for one purpose under a :class:`Key`, and
:func:`read` holds one to the keys of a ring, its purpose, its issuer and
its audience at the instant it is handed. :func:`random_token` draws a
token of random bytes alone, kept by its :func:`hash_of`. :class:`Codes`
mints a one-time code for a purpose and a subject and keeps it by an HMAC,
and :class:`Totp` works out and checks the codes an authenticator app
shows.

Every key, token and code is a credential, a
:class:`~lunarlight.secret.Secret`: it crosses to the engine beside the
request, never written into it, and one the engine makes comes back as
one. Random bytes are the caller's to draw, as a component reads no source
of its own. What the engine refuses raises :class:`TokenError`, whose
``kind`` every language shares.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable, Iterator
from datetime import UTC, datetime, timedelta
from enum import Enum
from typing import Any, Final, Literal, NamedTuple
from urllib.parse import quote

import lunarlight_native
from lunarlight.secret import Lent, Secret, instant
from lunarlight_native import Failed, Failure, Fault, Refusal, _native, shown, whole

__all__ = [
    "MOST_SUBJECT_BYTES",
    "TOTP_DIGITS",
    "TOTP_STEP",
    "VERSION",
    "Claims",
    "Codes",
    "Drawn",
    "Key",
    "Minted",
    "MintedCode",
    "TokenError",
    "Totp",
    "hash_hex_holds",
    "hash_holds",
    "hash_of",
    "mint",
    "random_token",
    "read",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("token", VERSION)

MOST_SUBJECT_BYTES: Final = 128
"""The most bytes of UTF-8 a subject, or an issuer or account an
``otpauth://`` address names, is written in."""

TOTP_STEP: Final = 30
"""The seconds of a TOTP step."""

TOTP_DIGITS: Final = 6
"""The digits of a TOTP code where none are asked for."""


class _Untaken(Enum):
    """No step taken yet: ``None`` is no step, and a step taken is never
    read as none, so that no code is taken twice."""

    UNTAKEN = "untaken"


_EPOCH: Final = datetime(1970, 1, 1, tzinfo=UTC)


class TokenError(Refusal, ValueError):
    """What the engine refuses, by its ``kind``: of a token read,
    ``malformed``, ``unknown_key``, ``bad_signature``, ``wrong_purpose``,
    ``expired`` and the like; of what is asked, ``weak_key``, ``bad_lasts``,
    ``bad_digits``, ``bad_secret`` and the like."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


def _refusal(said: Failed) -> TokenError:
    return TokenError(said.kind, said.message)


def _raised(failure: Failure) -> TokenError | Fault | ValueError:
    """A refusal of the engine's as :class:`TokenError`; a request that could
    not be read, or a fault, as every package raises one."""
    return lunarlight_native.error(failure, {}, default=_refusal)


def _called(call: Callable[..., Any], *given: Any, lent: Lent) -> Any:
    """What ``call`` answers ``given`` and the secrets ``lent``, each refusal
    raised as this package raises it. The secrets are exposed in the call
    itself, so that none is a local of this frame, which a traceback that
    shows them would show."""
    try:
        return call(*given, lent.expose())
    except Failure as failure:
        raise _raised(failure) from None


def _milliseconds(now: datetime) -> int:
    """``now``, refused without an offset from UTC, as its milliseconds since
    1970."""
    return (instant(now) - _EPOCH) // timedelta(milliseconds=1)


def _at(seconds: int) -> datetime:
    """The instant of ``seconds`` since 1970, in UTC."""
    return _EPOCH + timedelta(seconds=seconds)


class Key(NamedTuple):
    """A key by its ``id``: its JWK, or of an Ed25519 private key that signs,
    its PEM, each a :class:`~lunarlight.secret.Secret`."""

    id: str
    jwk: Secret | None = None
    pem: Secret | None = None

    def lent(self, lent: Lent) -> dict[str, Any]:
        """The key as a request names it, its secrets ``lent``."""
        named: dict[str, Any] = {"id": self.id}
        if self.jwk is not None:
            named["jwk"] = {"secret": lent.place(self.jwk)}
        if self.pem is not None:
            named["pem"] = {"secret": lent.place(self.pem)}
        return named


class Minted(NamedTuple):
    """A token minted: the ``token`` handed to its holder, the ``hash`` it is
    kept by, and when it was ``issued`` and ``expires``."""

    token: Secret
    hash: str
    issued: datetime
    expires: datetime


class Claims(NamedTuple):
    """What a token read says: the key it was signed with, its purpose, when
    it was issued and expires, its subject and issuer where it names them,
    the hash it is kept by, and ``until``, when a store may forget it was
    taken."""

    key_id: str
    purpose: str
    issued: datetime
    expires: datetime
    subject: str | None
    issuer: str | None
    hash: str
    until: datetime


class Drawn(NamedTuple):
    """A token of random bytes alone, and the ``hash`` it is kept by."""

    token: Secret
    hash: str


class MintedCode(NamedTuple):
    """A one-time code minted: the ``code`` sent to its holder, and the
    ``kept`` form it is held to."""

    code: Secret
    kept: str


def _secret(answer: Iterator[Any], field: str) -> tuple[dict[str, Any], Secret]:
    """The JSON of an ``answer``, and the secret it names as ``field`` by its
    place among those beside it. The answer is read a part at a time, each
    secret held as it is read, so that none is a local of a frame."""
    answered: dict[str, Any] = json.loads(next(answer))
    made = list(map(Secret, next(answer)))
    return answered, made[answered[field]["secret"]]


def mint(
    signing: Key,
    purpose: str,
    lasts: int,
    now: datetime,
    random: bytes,
    subject: str | None = None,
    issuer: str | None = None,
    audience: str | None = None,
) -> Minted:
    """A token for ``purpose`` signed under ``signing``, lasting ``lasts``
    seconds from ``now``, its id drawn from ``random``, naming the
    ``subject``, ``issuer`` and ``audience`` given."""
    lent = Lent()
    request: dict[str, Any] = {
        "signing": signing.lent(lent),
        "purpose": purpose,
        "lasts": lasts,
        "now": _milliseconds(now),
    }
    for name, given in (("subject", subject), ("issuer", issuer), ("audience", audience)):
        if given is not None:
            request[name] = given
    answered, token = _secret(iter(_called(_native.token_mint, json.dumps(request), random, lent=lent)), "token")
    return Minted(token, answered["hash"], _at(answered["issued"]), _at(answered["expires"]))


def read(
    token: Secret,
    keys: Iterable[Key],
    purpose: str,
    now: datetime,
    leeway: int | None = None,
    issuer: str | None = None,
    audience: str | None = None,
    written: bool | None = None,
) -> Claims:
    """The claims of ``token``, held to ``keys``, ``purpose``, ``issuer`` and
    ``audience`` at ``now``, within ``leeway`` seconds of its times or the
    engine's. ``written``, where given, says whether a store has written the
    token as taken: a token is taken once, and refused as ``already_used``
    the next time."""
    lent = Lent()
    request: dict[str, Any] = {
        "keys": [key.lent(lent) for key in keys],
        "purpose": purpose,
        "now": _milliseconds(now),
        "token": {"secret": lent.place(token)},
    }
    optional = (("leeway", leeway), ("issuer", issuer), ("audience", audience), ("written", written))
    for name, given in optional:
        if given is not None:
            request[name] = given
    claims = json.loads(_called(_native.token_read, json.dumps(request), lent=lent))
    return Claims(
        claims["key_id"],
        claims["purpose"],
        _at(claims["issued"]),
        _at(claims["expires"]),
        claims["subject"],
        claims["issuer"],
        claims["hash"],
        _at(claims["until"]),
    )


def random_token(random: bytes) -> Drawn:
    """A token of 32 of ``random`` alone, and its hash."""
    try:
        answered, token = _secret(iter(_native.token_random(random)), "token")
    except Failure as failure:
        raise _raised(failure) from None
    return Drawn(token, answered["hash"])


def _hashed(token: Secret, **kept: str) -> Any:
    lent = Lent()
    request: dict[str, Any] = {"token": {"secret": lent.place(token)}, **kept}
    return json.loads(_called(_native.token_hash, json.dumps(request), lent=lent))


def hash_of(token: Secret) -> str:
    """The hash ``token`` is kept by."""
    hashed: str = _hashed(token)
    return hashed


def hash_holds(token: Secret, written: str) -> bool:
    """Whether ``token`` is the one the hash ``written`` is of.

    :raises TokenError: of kind ``bad_hash`` where it is not written as one.
    """
    holds: bool = _hashed(token, written=written)
    return holds


def hash_hex_holds(token: Secret, hex: str) -> bool:
    """Whether ``token`` is the one of the kept hash whose digits alone are
    ``hex``, for a store that keeps them without what :func:`hash_of`
    writes before them.

    :raises TokenError: of kind ``bad_hash`` where it is not 64 lowercase
        hex digits.
    """
    holds: bool = _hashed(token, hex=hex)
    return holds


class Codes:
    """One-time codes kept under ``key``, of ``digits`` digits or the
    engine's: each is kept by an HMAC of its purpose, its subject and
    itself, so a kept code tells nothing of the code."""

    __slots__ = ("_digits", "_key")

    def __init__(self, key: Secret, digits: int | None = None) -> None:
        self._key = key
        self._digits = digits

    @shown
    def __repr__(self) -> str:
        return f"Codes(digits={self._digits!r})"

    def _request(self, lent: Lent, purpose: str, subject: str) -> dict[str, Any]:
        request: dict[str, Any] = {"key": {"secret": lent.place(self._key)}, "purpose": purpose, "subject": subject}
        if self._digits is not None:
            request["digits"] = self._digits
        return request

    def mint(self, purpose: str, subject: str, random: bytes) -> MintedCode:
        """A code for ``purpose`` and ``subject``, drawn from ``random``."""
        lent = Lent()
        request = self._request(lent, purpose, subject)
        answered, code = _secret(iter(_called(_native.token_code_mint, json.dumps(request), random, lent=lent)), "code")
        return MintedCode(code, answered["kept"])

    def kept(self, purpose: str, subject: str, code: Secret) -> str:
        """The kept form of ``code`` for ``purpose`` and ``subject``."""
        lent = Lent()
        request = self._request(lent, purpose, subject)
        request["code"] = {"secret": lent.place(code)}
        kept: str = json.loads(_called(_native.token_code_kept, json.dumps(request), lent=lent))
        return kept

    def holds(self, kept: str, purpose: str, subject: str, presented: Secret) -> bool:
        """Whether ``presented`` is the code ``kept`` for ``purpose`` and
        ``subject``."""
        lent = Lent()
        request = self._request(lent, purpose, subject)
        request["kept"] = kept
        request["presented"] = {"secret": lent.place(presented)}
        holds: bool = json.loads(_called(_native.token_code_holds, json.dumps(request), lent=lent))
        return holds


def _labelled(name: str) -> str:
    """``name``, an issuer or an account, as an ``otpauth://`` address holds
    it: every byte but the unreserved ones of RFC 3986 percent-encoded."""
    if not name or len(name.encode()) > MOST_SUBJECT_BYTES or ":" in name:
        raise TokenError("bad_label", "an issuer or account is empty, too long, or holds a `:`")
    return quote(name, safe="")


class Totp:
    """A secret shared with an authenticator app, and the digits of its
    codes.

    The secret never prints, and leaves only through :meth:`base32` and
    :meth:`uri`, where the application shows it once. A code carries no
    count and no record of its use: :meth:`check` answers the step a code
    holds at, and the caller keeps the last step it took and hands it back
    as ``after``, so a code is taken once."""

    __slots__ = ("_digits", "_secret")

    def __init__(self, secret: Secret, digits: int | None) -> None:
        self._secret = secret
        self._digits = digits
        # The engine reads the secret and the digits at once, so neither is
        # refused later, at a code.
        self.code(0)

    @classmethod
    def from_base32(cls, text: str) -> Totp:
        """The secret ``text`` writes in base32, as an app's setup shows it
        or a person types it: letters in either case, spaces anywhere, and
        ``=`` only at its end.

        :raises TokenError: of kind ``bad_secret`` where it is no base32 of a
            secret of 16 to 64 bytes.
        """
        held = Secret(whole(text))
        # As base32 writes it: what the engine reads is whole bytes, so this
        # is the same secret, and the same codes.
        written = held.derived(held.expose().replace(" ", "").rstrip("=").upper())
        # The engine may refuse it, and a traceback that shows this frame
        # would show a secret handed as a text.
        del text
        totp = cls(held, None)
        totp._secret = written
        return totp

    def digits(self, digits: int) -> Totp:
        """The same secret, its codes of ``digits`` digits.

        :raises TokenError: of kind ``bad_digits`` outside 6 to 8.
        """
        return Totp(self._secret, digits)

    @shown
    def __repr__(self) -> str:
        return f"Totp(digits={self._digits!r})"

    def base32(self) -> Secret:
        """The secret in base32, upper case and without padding."""
        return self._secret

    def uri(self, issuer: str, account: str) -> Secret:
        """The ``otpauth://`` address an authenticator app reads the secret
        from: the ``issuer`` and the ``account`` with a ``:`` between them,
        and the secret, the issuer again, the algorithm, the digits and the
        seconds of a step as its query. It holds the secret, so it is a
        :class:`~lunarlight.secret.Secret`.

        :raises TokenError: of kind ``bad_label`` where either name is empty,
            longer than :data:`MOST_SUBJECT_BYTES`, or holds a ``:``.
        """
        by = _labelled(issuer)
        label = f"{by}:{_labelled(account)}"
        digits = TOTP_DIGITS if self._digits is None else self._digits
        return Secret(
            f"otpauth://totp/{label}?secret={self._secret.expose()}&issuer={by}"
            f"&algorithm=SHA1&digits={digits}&period={TOTP_STEP}"
        )

    def _request(self, lent: Lent) -> dict[str, Any]:
        request: dict[str, Any] = {"secret": {"secret": lent.place(self._secret)}}
        if self._digits is not None:
            request["digits"] = self._digits
        return request

    def code(self, step: int) -> Secret:
        """The code of ``step``, written in decimal with its leading zeros.

        :raises TokenError: of kind ``bad_step`` where it is no whole number
            from 0 to the most a step is.
        """
        lent = Lent()
        request = self._request(lent)
        request["step"] = step
        return Secret(_called(_native.token_totp_code, json.dumps(request), lent=lent))

    def check(
        self, now: datetime, presented: str, after: int | Literal[_Untaken.UNTAKEN] = _Untaken.UNTAKEN
    ) -> int | None:
        """The step ``presented`` holds at, at ``now``: the latest of the step
        now and the one either side whose code it is, past ``after``, the
        last step taken, or ``None``. What is not as many digits as a code
        is holds nothing.

        :raises TokenError: of kind ``bad_step`` where ``after`` is no whole
            number from 0 to the most a step is, ``None`` among them, before
            any code is worked out: a step taken is never read as none.
        """
        lent = Lent()
        request = self._request(lent)
        request["presented"] = {"secret": lent.place(Secret(whole(presented)))}
        # A code is a credential, let go of before anything can refuse.
        del presented
        request["now"] = _milliseconds(now)
        if not isinstance(after, _Untaken):
            request["after"] = after
        held: int | None = json.loads(_called(_native.token_totp_check, json.dumps(request), lent=lent))
        return held
