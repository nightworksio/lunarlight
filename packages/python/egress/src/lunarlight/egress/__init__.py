"""Where a connection may be made, judged by a policy before it is made,
with the engine of the Rust crate ``lunarlight-egress``, reached through
``lunarlight-native``.

An :class:`Egress` is a policy: where a connection may lead, an
:class:`Outward`, the only hosts it may lead to, how a special-use name is
taken, a :class:`SpecialUse`, the hosts of one label it may lead to and this
host's own addresses, which none leads back to. :meth:`Egress.dialing`
judges a dial and :meth:`Egress.opening` a WebSocket's handshake, each
asking the caller's :data:`Resolver` for a name it looks up.

What passes says the addresses the connection may be made to. Connect to
one of them and not to the name again, which may stand for another address
by then. A connection that is not let through is :class:`Refused`, by a
``kind`` every language shares, and :func:`internal_ranges` are the ranges a
policy refuses as internal, for a firewall's rules or a list you show.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from enum import StrEnum
from ipaddress import IPv4Address, IPv6Address
from types import TracebackType
from typing import Any, Final, NoReturn, TypeAlias, cast, final

import lunarlight_native
from lunarlight.secret import Lent, Misdirected, MisdirectedKind, Secret, SecretText, without_credentials
from lunarlight_native import Failed, Failure, Fault, Refusal, shown
from lunarlight_native import _native as native

__all__ = [
    "VERSION",
    "Address",
    "Dialed",
    "Egress",
    "NotAHost",
    "Opened",
    "Outward",
    "Refused",
    "Resolver",
    "SpecialUse",
    "internal_ranges",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("egress", VERSION)

Address: TypeAlias = str | IPv4Address | IPv6Address
"""An address, as its text or as ``ipaddress`` reads one."""

Resolver: TypeAlias = Callable[[str], Iterable[Address]]
"""What looks a name up: every address the host stands for, none where it
stands for nothing. One that raises refuses the connection as
``unresolved``, and what it raised is the refusal's cause."""


class Outward(StrEnum):
    """Where a connection may lead."""

    ONLY = "only"
    """Outward only: a host that stands for any internal address is refused.
    It is the standard, and the one for a place anybody else may choose."""
    NAMES_UNCHECKED = "names_unchecked"
    """Only what the host is written as is judged, for a host that looks
    names up itself: a name that leads inward is not caught."""
    INTERNAL_ALLOWED = "internal_allowed"
    """Inward too, for a stack that calls its own services. A place anybody
    else may choose must not be judged by it."""


class SpecialUse(StrEnum):
    """How a special-use name, such as ``printer.local``, is taken."""

    REFUSED = "refused"
    """Refused as it is written, before anyone is asked what it stands for.
    It is the standard."""
    LOOKED_UP = "looked_up"
    """Looked up as any other name is, and judged by the addresses it stands
    for."""


class NotAHost(Refusal, ValueError):
    """An entry of a policy's ``hosts`` that is no host on its own, or one of
    its ``one_label`` that is no host of one label. ``place`` is where it
    stands in its list, the first being 1, ``reason`` the name every
    language shares of what is wrong with it, a
    :class:`~lunarlight.secret.HostFault`'s or ``labels``, and ``at`` the
    byte of the entry that is at. Neither it nor its message says the entry,
    which may be a URL that carries a credential."""

    kind: Final = "not_a_host"

    def __init__(self, place: int, reason: str, at: int, message: str) -> None:
        super().__init__(message)
        self.place = place
        self.reason = reason
        self.at = at


class Refused(Refusal):
    """A connection that is not let be made, by its ``kind``:

    - ``host`` or ``port``: the dial is none a connection is made to;
    - ``nameless`` or ``addressed``: the URL has no host every reader of it
      finds, or a host written as no client reads it;
    - ``unresolved`` or ``nowhere``: the host could not be looked up, or
      stands for nothing;
    - ``internal``, ``special_use``, ``one_label``, ``unlisted`` or ``own``:
      the policy does not let a connection lead there;
    - ``cleartext``: a secret would cross in the clear;
    - ``misdirected``: a secret would go where it is not bound to, which
      ``misdirected`` says, and is ``None`` for every other kind.
    """

    def __init__(self, kind: str, message: str, misdirected: Misdirected | None = None) -> None:
        super().__init__(message)
        self.kind = kind
        self.misdirected = misdirected


def _refused(said: Failed) -> Refused:
    detail = said.detail
    if said.kind != "misdirected":
        return Refused(said.kind, said.message)
    held = Misdirected(MisdirectedKind(detail["reason"]), detail["secret"], detail["host"])
    return Refused(said.kind, said.message, held)


def _misnamed(said: Failed) -> NotAHost:
    detail = said.detail
    return NotAHost(int(detail["place"]), str(detail["reason"]), int(detail["at"]), said.message)


_MISNAMED: Final[Mapping[str, Callable[[Failed], NotAHost]]] = {"not_a_host": _misnamed}


@final
@dataclass(frozen=True, slots=True)
class Dialed:
    """A dial the policy lets be made: the ``host`` as the connection is made
    to it, and the ``addresses`` it may be made to and nothing else, or
    ``None`` where the policy holds it to none."""

    host: str
    addresses: tuple[str, ...] | None


@final
@dataclass(frozen=True, slots=True, repr=False)
class Opened:
    """A WebSocket's handshake the policy lets be sent: the ``url`` as the
    connection is made to it, with the secrets the handshake's had, and the
    ``addresses`` it may be made to and nothing else, or ``None`` where the
    policy holds it to none. It shows its URL without a query, a login or
    anything else of it that may be a credential, as one is written there
    plain as often as not."""

    url: SecretText
    addresses: tuple[str, ...] | None

    @shown
    def __repr__(self) -> str:
        return f"Opened({without_credentials(self.url.redacted())}, addresses={self.addresses})"


def _texts(addresses: Iterable[Address]) -> list[str]:
    return [str(address) for address in addresses]


def _held(addresses: Iterable[Address] | None) -> dict[str, list[str]]:
    """What a connection is held to already, as a member of its request. It
    is left out where there is none, as the engine refuses a bound that is
    ``None``: one the caller lost would read as one nobody asked for."""
    return {} if addresses is None else {"held": _texts(addresses)}


def _passed(answer: str) -> tuple[dict[str, Any], tuple[str, ...] | None]:
    """What the engine let through, and its addresses."""
    said: dict[str, Any] = json.loads(answer)
    held = said["addresses"]
    return said, None if held is None else tuple(held)


@final
class Egress:
    """A policy of where a connection may be made, made once and asked of
    each connection. Left out, a part is the standard policy's: outward
    only, to any host, no special-use name, no host of one label.

    ``hosts`` are the only hosts a connection may lead to, or ``None`` for
    any; ``one_label`` the hosts of one label, such as ``db``, it may lead to
    wherever they are, each other one being refused unasked; and ``own``
    this host's own addresses, which no connection leads back to however the
    rest is judged.

    :raises NotAHost: where an entry of ``hosts`` or ``one_label`` is none.
    :raises ValueError: where one of ``own`` is no address.
    """

    __slots__ = ("_native",)

    _native: native.Egress

    def __init__(
        self,
        *,
        outward: Outward = Outward.ONLY,
        hosts: Iterable[str] | None = None,
        special_use: SpecialUse = SpecialUse.REFUSED,
        one_label: Iterable[str] = (),
        own: Iterable[Address] = (),
    ) -> None:
        policy: dict[str, Any] = {
            "outward": Outward(outward).value,
            "special_use": SpecialUse(special_use).value,
            "one_label": list(one_label),
            "own": _texts(own),
        }
        if hosts is not None:
            policy["hosts"] = list(hosts)
        try:
            self._native = native.Egress(json.dumps(policy))
        except Failure as failure:
            raise lunarlight_native.error(failure, _MISNAMED) from None

    def dialing(
        self,
        host: str,
        port: int,
        resolve: Resolver,
        *,
        tls: bool,
        writes: Iterable[Secret] = (),
        cleartext: bool = False,
        held: Iterable[Address] | None = None,
    ) -> Dialed:
        """The dial to ``host`` at ``port``, over TLS where ``tls``, as the
        policy lets it be made, with a name looked up by ``resolve``. It is
        held to the addresses ``held`` already, where they are given.

        ``writes`` is every secret written over it once it is open, each held
        to the hosts it is bound to. A connection that opens plain writes them
        once it is secured, unless ``cleartext`` says it writes them before.

        :raises Refused: where the policy does not let it be made.
        :raises ValueError: where ``port`` is no port, or an address of
            ``held`` or of the resolver's is none.
        """
        lent = Lent()
        for secret in writes:
            lent.place(secret)
        dial = json.dumps({"host": host, "port": port, "tls": tls, "cleartext": cleartext} | _held(held))
        said, addresses = _passed(
            _looked_up(lambda: self._native.dialing(dial, lent.expose(), lent.names(), lent.bounds()), resolve)
        )
        return Dialed(said["host"], addresses)

    def opening(
        self,
        url: str | Secret | SecretText,
        resolve: Resolver,
        *,
        headers: Iterable[tuple[str, str | Secret | SecretText]] = (),
        cleartext: bool = False,
        held: Iterable[Address] | None = None,
    ) -> Opened:
        """The WebSocket's handshake to ``url`` with ``headers``, as the policy
        lets it be sent, with a name looked up by ``resolve``. The URL and
        each header may carry a secret, such as the ``?token=`` of a URL,
        which is sent over ``ws`` only where ``cleartext`` allows it, and to
        no host but those it is bound to. It is held to the addresses ``held`` already, where they are given.

        :raises Refused: where the policy does not let it be sent.
        :raises ValueError: where an address of ``held`` or of the resolver's
            is none.
        """
        lent = Lent()
        handshake = json.dumps(
            {
                "url": lent.pieces(SecretText.of(url)),
                "headers": [[name, lent.pieces(SecretText.of(value))] for name, value in headers],
                "cleartext": cleartext,
            }
            | _held(held)
        )
        said, addresses = _passed(
            _looked_up(lambda: self._native.opening(handshake, lent.expose(), lent.names(), lent.bounds()), resolve)
        )
        return Opened(lent.text(said["url"]), addresses)


class _Raised:
    """Holds the first error its blocks raise, whichever it is, in place of
    letting it out. What asks the program itself to end, such as an interrupt,
    goes on."""

    error: Exception | None = None

    def __enter__(self) -> _Raised:
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None
    ) -> bool:
        if not isinstance(error, Exception):
            return False
        if self.error is None:
            self.error = error
        return True


def _raise(refused: Exception, cause: Exception | None) -> NoReturn:
    """Raises ``refused`` with what a resolver raised as its cause, if any."""
    raise refused from cause


def _looked_up(start: Callable[[], object], resolve: Resolver) -> str:
    """What the question loop ``start`` begins comes to, each name looked up
    by ``resolve``. What a resolver raises is told the engine as
    ``unresolved`` and nothing else of it, and is the refusal's cause.

    :raises Refused: as the engine refuses.
    """
    raised = _Raised()

    def answer(question: dict[str, Any]) -> dict[str, Any]:
        if (question["port"], question["call"]) != ("resolver", "addresses"):
            raise Fault("the engine asked the resolver what it does not answer")
        with raised:
            return {"ok": _texts(resolve(question["host"]))}
        return {"error": "unresolved"}

    try:
        return cast(str, lunarlight_native.asked(start(), answer))
    except Failure as failure:
        refused = lunarlight_native.error(failure, {}, default=_refused)
    _raise(refused, raised.error)


def internal_ranges() -> list[str]:
    """The ranges a policy refuses as internal, each in CIDR notation, in the
    order of their addresses and none within a wider one. An address is
    judged by :meth:`Egress.dialing` and not by this list, as an IPv6
    address that carries an IPv4 one is judged by the IPv4 one."""
    ranges: list[str] = json.loads(native.egress_internal_ranges())
    return ranges
