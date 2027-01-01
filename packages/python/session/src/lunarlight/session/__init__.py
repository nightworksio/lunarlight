"""A cookie session's core, with the engine of the Rust crate
``lunarlight-session``, reached through ``lunarlight-native``: the opaque
id a browser holds and the key the store keeps it under, where a session
stands against its idle and absolute limits, and the check that a request
which changes something was sent by the application's own pages.

A cookie's id and a form's tokens are credentials, each a
:class:`~lunarlight.secret.Secret`: they cross to the engine beside the
request, never written into it, and an id drawn comes back as one. Random
bytes are the caller's to draw, as a component reads no source of its own:
:func:`draw` takes 32 of them.

A request the check refuses raises :class:`SessionError`, whose ``kind``
every language shares.
"""

from __future__ import annotations

import json
from collections.abc import Iterable, Iterator
from enum import StrEnum
from typing import Any, Final, NamedTuple

import lunarlight_native
from lunarlight.secret import Lent, Secret
from lunarlight_native import Failed, Failure, Fault, Refusal, _native

__all__ = [
    "VERSION",
    "Drawn",
    "Sent",
    "SessionError",
    "Standing",
    "Stands",
    "check",
    "draw",
    "key",
    "read_key",
    "standing",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("session", VERSION)


class SessionError(Refusal, ValueError):
    """What the engine refuses, by its ``kind``: ``cross_origin`` or
    ``form_token`` for a request that was not sent by the application's own
    pages, ``bad_origin`` for an origin of the application's that is none,
    ``bad_key`` for a kept key that is not written as one, and ``unrandom``
    for fewer random bytes than an id is drawn from."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


def _refusal(said: Failed) -> SessionError:
    return SessionError(said.kind, said.message)


def _raised(failure: Failure) -> SessionError | Fault | ValueError:
    """A refusal of the engine's as :class:`SessionError`; a request that
    could not be read, or a fault, as every package raises one."""
    return lunarlight_native.error(failure, {}, default=_refusal)


class Drawn(NamedTuple):
    """A new session: its ``id``, the cookie's value, and the ``key`` the
    store keeps it under."""

    id: Secret
    key: str


class Stands(StrEnum):
    """Where a session stands against its limits."""

    LIVE = "live"
    """It holds, and its last use was written lately."""

    TOUCH = "touch"
    """It holds, and its last use is written again now."""

    IDLE = "idle"
    """It was left unused for its idle time, and is ended."""

    EXPIRED = "expired"
    """It is older than its absolute lifetime, and is ended."""


class Standing(NamedTuple):
    """Where a session stands, and the seconds its cookie is kept for, its
    ``Max-Age``."""

    stands: Stands
    left: int


class Sent(StrEnum):
    """Where a request was sent from, as the browser says."""

    OWN = "own"
    """From the application's own pages, by a person's own hand, or by a
    method that changes nothing."""

    ELSEWHERE = "elsewhere"
    """From another site's page."""

    UNSAID = "unsaid"
    """The browser says neither, so the session's form token decides."""


def _asked(call: Any, request: dict[str, Any], lent: Lent | None = None) -> Any:
    """What ``call`` answers ``request``, read from JSON, each secret
    ``lent`` beside it."""
    try:
        if lent is None:
            return json.loads(call(json.dumps(request)))
        return json.loads(call(json.dumps(request), lent.expose()))
    except Failure as failure:
        raise _raised(failure) from None


def draw(random: bytes) -> Drawn:
    """A new session's id, drawn from 32 of ``random``, and its key.

    :raises SessionError: of kind ``unrandom`` where there are fewer.
    """
    try:
        # Read a part at a time, each secret held as it is read: the id is a
        # local of no frame, which a reporter's traceback would show.
        answer: Iterator[Any] = iter(_native.session_draw(random))
    except Failure as failure:
        raise _raised(failure) from None
    answered = json.loads(next(answer))
    made = list(map(Secret, next(answer)))
    return Drawn(made[answered["id"]["secret"]], answered["key"])


def key(id: Secret) -> str:
    """The key the store keeps the session of ``id`` under, whatever the
    cookie presented: one the store does not hold is found missing."""
    lent = Lent()
    keyed: str = _asked(_native.session_key, {"presented": {"secret": lent.place(id)}}, lent)["key"]
    return keyed


def read_key(written: str) -> str:
    """The key ``written``, read back only as it is written.

    :raises SessionError: of kind ``bad_key`` where it is not one.
    """
    keyed: str = _asked(_native.session_key, {"written": written}, Lent())["key"]
    return keyed


def standing(created: int, seen: int, now: int, idle: int | None = None, absolute: int | None = None) -> Standing:
    """Where a session signed in to at ``created`` and last written as used
    at ``seen`` stands at ``now``, each in whole seconds since the Unix
    epoch, against its ``idle`` and ``absolute`` limits in seconds, or the
    engine's where they are ``None``."""
    request: dict[str, Any] = {"created": created, "seen": seen, "now": now}
    if idle is not None:
        request["idle"] = idle
    if absolute is not None:
        request["absolute"] = absolute
    answered = _asked(_native.session_standing, request)
    return Standing(Stands(answered["standing"]), answered["left"])


Header = str | list[str] | None
"""A header as the check reads it: ``None`` where the request carries none,
its text where it carries one, and the list of its values where it carries
it more often."""


def check(
    origins: Iterable[str],
    method: str,
    site: Header,
    origin: Header,
    form: tuple[Secret, Secret | None] | None = None,
) -> Sent:
    """Whether a request of ``method`` may change something, by its
    ``Sec-Fetch-Site`` and its ``Origin``, against the application's own
    ``origins``; and, where it says neither, by ``form``: the session's
    token and the one the request carried back, or ``None`` where it
    carried none.

    :raises SessionError: of kind ``cross_origin`` or ``form_token`` where
        it is refused, and ``bad_origin`` where an origin is none.
    """
    lent = Lent()
    request: dict[str, Any] = {"origins": list(origins), "method": method, "site": site, "origin": origin}
    if form is not None:
        expected, presented = form
        request["form"] = {
            "expected": {"secret": lent.place(expected)},
            "presented": None if presented is None else {"secret": lent.place(presented)},
        }
    return Sent(_asked(_native.session_check, request, lent)["sent"])
