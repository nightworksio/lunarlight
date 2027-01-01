"""Passkeys on the server, with the engine of the Rust crate
``lunarlight-webauthn``, reached through ``lunarlight-native``.

A :class:`RelyingParty` is read from the JSON text of its configuration.
It begins a registration or an authentication with a challenge drawn from
random bytes the caller hands, as a component reads no source of its own,
and answers the options the browser is handed and the ceremony the caller
keeps until the browser answers. It finishes each against that ceremony,
every signature checked by the engine, and answers the credential record
the caller keeps.

A configuration, a ceremony, a credential record and a browser's response
are each the JSON text the crate reads and writes, kept byte for byte as it
writes them. No secret crosses: a passkey's private half never leaves its
authenticator. What the engine refuses raises :class:`WebauthnError`, whose
``kind`` every language shares, in the order a ceremony is checked in.

Apple's App Attest, Android's key attestation and the metadata of
authenticators are not carried here.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable
from datetime import UTC, datetime, timedelta
from typing import Any, Final, NamedTuple

import lunarlight_native
from lunarlight.secret import instant
from lunarlight_native import Failed, Failure, Fault, Refusal, _native, shown

__all__ = [
    "VERSION",
    "Authenticated",
    "Begun",
    "Registered",
    "RelyingParty",
    "User",
    "WebauthnError",
    "ceremony",
    "record",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("webauthn", VERSION)

_EPOCH: Final = datetime(1970, 1, 1, tzinfo=UTC)


class WebauthnError(Refusal, ValueError):
    """What the engine refuses, by its ``kind``: a setting of the
    configuration, a record or ceremony that is not one, or the first check
    of a ceremony that fails."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


def _refusal(said: Failed) -> WebauthnError:
    return WebauthnError(said.kind, said.message)


def _called(call: Callable[..., Any], *given: Any) -> Any:
    """What ``call`` answers ``given``: a refusal of the engine's raised as
    :class:`WebauthnError`, a request that could not be read or a fault as
    every package raises one."""
    try:
        return call(*given)
    except Failure as failure:
        raised: WebauthnError | Fault | ValueError = lunarlight_native.error(failure, {}, default=_refusal)
        raise raised from None


def _milliseconds(now: datetime) -> int:
    """``now``, refused without an offset from UTC, as its milliseconds since
    1970."""
    return (instant(now) - _EPOCH) // timedelta(milliseconds=1)


def _extensions(listed: list[int] | None) -> bytes | None:
    return None if listed is None else bytes(listed)


class User(NamedTuple):
    """A user a passkey is registered for: the handle the authenticator
    keeps, which names no person, and the names the browser shows."""

    id: bytes
    name: str
    display_name: str


class Begun(NamedTuple):
    """A ceremony begun: the ``options`` the browser is handed, as their
    JSON text, and the ``ceremony`` the caller keeps until it answers."""

    options: str
    ceremony: str


class Registered(NamedTuple):
    """A passkey registered: the ``record`` the caller keeps, whether the
    user was verified, and the authenticator's extensions, as CBOR, where
    it sent any."""

    record: str
    user_verified: bool
    extensions: bytes | None


class Authenticated(NamedTuple):
    """A person signed in with a passkey: its ``record`` brought up to date,
    for the caller to keep in its place, whether the user was verified,
    whether the authenticator's counter went back, which can tell of a
    cloned authenticator, and its extensions, as CBOR, where it sent any."""

    record: str
    user_verified: bool
    counter_regressed: bool
    extensions: bytes | None


def _begun(written: str) -> Begun:
    begun = json.loads(written)
    return Begun(begun["options"], begun["ceremony"])


class RelyingParty:
    """A relying party, read from the JSON text of its configuration.

    :raises WebauthnError: of the kind of the first setting that cannot
        hold.
    """

    __slots__ = ("_configuration",)

    def __init__(self, configuration: str) -> None:
        _called(_native.webauthn_configuration, configuration)
        self._configuration = configuration

    @shown
    def __repr__(self) -> str:
        return f"RelyingParty({self._configuration!r})"

    def begin_registration(self, user: User, now: datetime, random: bytes, excluded: Iterable[str] = ()) -> Begun:
        """A registration of a passkey for ``user`` begun at ``now``, its
        challenge drawn from ``random``, the records ``excluded`` named so
        that no authenticator registers twice."""
        request = {
            "configuration": self._configuration,
            "now": _milliseconds(now),
            "user": {"id": list(user.id), "name": user.name, "display_name": user.display_name},
            "excluded": list(excluded),
        }
        return _begun(_called(_native.webauthn_begin_registration, json.dumps(request), random))

    def begin_authentication(self, now: datetime, random: bytes, allowed: Iterable[str] = ()) -> Begun:
        """An authentication begun at ``now``, its challenge drawn from
        ``random``, with the passkeys of the records ``allowed``, or any
        passkey the browser holds where it names none."""
        request = {"configuration": self._configuration, "now": _milliseconds(now), "allowed": list(allowed)}
        return _begun(_called(_native.webauthn_begin_authentication, json.dumps(request), random))

    def finish_registration(self, ceremony: str, response: str, now: datetime) -> Registered:
        """The browser's ``response`` to a registration, checked against the
        ``ceremony`` it answers at ``now``."""
        request: dict[str, Any] = {
            "configuration": self._configuration,
            "ceremony": ceremony,
            "response": response,
            "now": _milliseconds(now),
        }
        registered = json.loads(_called(_native.webauthn_finish_registration, json.dumps(request)))
        return Registered(registered["record"], registered["user_verified"], _extensions(registered["extensions"]))

    def finish_authentication(self, ceremony: str, response: str, record: str, now: datetime) -> Authenticated:
        """The browser's ``response`` to an authentication, checked against
        the ``ceremony`` it answers at ``now`` with the passkey of
        ``record``."""
        request: dict[str, Any] = {
            "configuration": self._configuration,
            "ceremony": ceremony,
            "response": response,
            "record": record,
            "now": _milliseconds(now),
        }
        signed_in = json.loads(_called(_native.webauthn_finish_authentication, json.dumps(request)))
        return Authenticated(
            signed_in["record"],
            signed_in["user_verified"],
            signed_in["counter_regressed"],
            _extensions(signed_in["extensions"]),
        )


def record(written: str) -> str:
    """The credential record ``written``, written again as the crate writes
    it.

    :raises WebauthnError: of kind ``record`` where it is not one.
    """
    again: str = _called(_native.webauthn_record, written)
    return again


def ceremony(written: str) -> str:
    """The ceremony ``written``, written again as the crate writes it.

    :raises WebauthnError: of kind ``ceremony`` where it is not one.
    """
    again: str = _called(_native.webauthn_ceremony, written)
    return again
