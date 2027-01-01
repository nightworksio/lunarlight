"""The hosts a secret may be sent to, and why a request that would send it
anywhere else is refused.

A key is read under a name a configuration gives, and sent to a URL the
same configuration gives. A change that keeps the name and writes another
URL sends the real key to whoever answers there. So the code that reads a
secret says where it may go, and the secret carries that with it.

A host is matched exactly, without wildcards: a host name as DNS writes
it, a name in another script in its A-labels, or an address. Case does not
count, one dot of the root is left out, and a port is no part of a host.
The engine reads each, since an A-label is read with IDNA's tables, so
every language takes and refuses the same entries.
"""

from __future__ import annotations

from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from enum import StrEnum
from typing import Any, NoReturn, final

from lunarlight_native import Failed, Refusal, Refusing, shown, whole
from lunarlight_native import _native as native

from . import _messages as messages


class HostFault(StrEnum):
    """What is wrong with a text that is no host on a list, by the name it
    has in every language. It says what is wrong and not what the text
    says: a text that is no host may be a whole URL, and a URL may carry a
    credential."""

    EMPTY = "empty"
    """It is empty, or only the root's dot."""
    TOO_LONG = "too_long"
    """It is longer than a name is."""
    EMPTY_LABEL = "empty_label"
    """A label of it is empty."""
    LABEL_TOO_LONG = "label_too_long"
    """A label of it is longer than a label is."""
    CHARACTER = "character"
    """It holds a character no host name does, such as a ``:``, a ``/``, an
    ``@`` or a ``*``."""
    HYPHEN = "hyphen"
    """A label of it begins or ends with a hyphen."""
    ADDRESS = "address"
    """It is bracketed or ends in a number, as an address does, and is not
    written as an address is."""
    UNREACHED = "unreached"
    """It has an A-label that writes no name a client reaches, such as
    ``xn--a``."""


class BoundError(Refusal, ValueError):
    """An entry of the hosts a secret is bound to that is not a host on its
    own. ``kind`` is ``not_a_host``; ``place`` is where the entry stands in
    the list, the first being 1; ``reason`` is what is wrong with it; and
    ``at`` is the byte of the entry the fault is at. Neither it nor its
    message says the entry, which may be a URL that carries a
    credential."""

    def __init__(self, place: int, reason: HostFault, at: int, message: str) -> None:
        super().__init__("not_a_host", message)
        self.place = place
        self.reason = reason
        self.at = at


def _refused(said: Failed) -> BoundError:
    detail = said.detail
    return BoundError(int(detail["place"]), HostFault(detail["reason"]), int(detail["at"]), said.message)


class MisdirectedKind(StrEnum):
    """Why a bound secret is not sent where a request would take it."""

    HOSTLESS = "hostless"
    """The request's URL has no host that every reader of it finds, or one
    that is not written as a name or an address is."""
    UNLISTED = "unlisted"
    """The host is not one the secret is bound to."""
    PLAIN = "plain"
    """The host is one the secret is bound to, and the request is plain
    ``http``, which the binding does not take."""


@final
@dataclass(frozen=True, slots=True)
class Misdirected:
    """A request that would send a bound secret to a host it is not bound
    to, or in the clear, and so is not sent. It names the secret by the
    name its configuration gives it and the host in the form it is matched
    in, and holds no value."""

    reason: MisdirectedKind
    """Why the secret is not sent."""
    secret: str | None
    """The name of the secret, where it has one."""
    host: str | None
    """The host the request would have taken the secret to, in the form it
    is matched in, or ``None`` where the URL has none that can be read:
    what stands in a host's place there is not shown."""

    @classmethod
    def read(cls, detail: Mapping[str, Any]) -> Misdirected:
        """The refusal ``detail`` says, as the engine writes one where it is
        lent a secret for a connection: for the kit's packages, which hand it
        on beside their own refusal."""
        return cls(MisdirectedKind(detail["reason"]), detail["secret"], detail["host"])

    @property
    def kind(self) -> str:
        """The reason's name, the same in every language."""
        return self.reason.value

    def __str__(self) -> str:
        """The refusal in the words of the crate's catalog, with the name of
        the secret where it has one."""
        match self.reason:
            case MisdirectedKind.HOSTLESS:
                said = messages.misdirected_hostless()
            case MisdirectedKind.UNLISTED:
                said = messages.misdirected_unlisted(str(self.host))
            case MisdirectedKind.PLAIN:
                said = messages.misdirected_plain(str(self.host))
        return said if self.secret is None else messages.misdirected_named(said, self.secret)


def _unchanged(kind: str) -> NoReturn:
    raise AttributeError(f"a {kind} is not changed")


@final
class Bound:
    """The only hosts a secret may be sent to, and whether it may go to them
    over plain ``http``.

    It is made by the code that reads the secret, which knows the service
    the secret is for, and is carried by the secret from then on
    (:meth:`Secret.bound_to`). An empty list lets the secret go nowhere: a
    list that came out empty is a mistake, and reading it as no list would
    let the secret go anywhere.
    """

    __slots__ = ("_hosts", "_plain")

    _hosts: tuple[str, ...]
    _plain: bool

    def __init__(self, hosts: Iterable[str] = ()) -> None:
        """The hosts ``hosts``, each a host name or an address, reached
        over ``https`` alone.

        :raises BoundError: where an entry is not a host on its own: it is
            empty, or carries a scheme, a port, a path, a user or a ``*``,
            or is neither a host name nor an address written as one is.
        :raises TypeError: where ``hosts`` is one text, which would be read
            a character at a time, or an entry is no text.
        """
        if isinstance(hosts, str | bytes):
            raise TypeError("the hosts a secret is bound to are a list of them, not one text")
        written = list(hosts)
        for entry in written:
            if not isinstance(entry, str):
                raise TypeError("a host a secret is bound to is a str")
        with Refusing({"not_a_host": _refused}):
            read = native.secret_hosts([whole(entry) for entry in written])
        object.__setattr__(self, "_hosts", tuple(read))
        object.__setattr__(self, "_plain", False)

    def __setattr__(self, name: str, value: object) -> NoReturn:
        _unchanged("Bound")

    def __delattr__(self, name: str) -> NoReturn:
        _unchanged("Bound")

    @classmethod
    def _of(cls, hosts: tuple[str, ...], plain: bool) -> Bound:
        """The hosts ``hosts``, which were read, over plain ``http`` too
        where ``plain`` says so."""
        made = object.__new__(cls)
        object.__setattr__(made, "_hosts", hosts)
        object.__setattr__(made, "_plain", plain)
        return made

    def over_plain(self) -> Bound:
        """The same hosts, reached over plain ``http`` as well as
        ``https``: for a service on a network the caller trusts that serves
        no TLS, or a stand-in for one that listens on this machine in a
        test. Said here and nowhere else, so that a URL written with
        ``http`` where ``https`` was meant does not send the secret in the
        clear."""
        return Bound._of(self._hosts, True)

    @property
    def hosts(self) -> tuple[str, ...]:
        """Every host, in the form it is matched in: the names in the
        order of their bytes, then the addresses by their numbers, an IPv6
        address in brackets."""
        return self._hosts

    @property
    def takes_plain(self) -> bool:
        """Whether the secret may go over plain ``http``."""
        return self._plain

    def narrowed(self, other: Bound) -> Bound:
        """What both this and ``other`` let through: the hosts that are on
        both lists, over plain ``http`` only where both take it. It is the
        binding of a value made from two secrets, and of a secret bound a
        second time: a binding is narrowed and never widened."""
        return Bound._of(tuple(host for host in self._hosts if host in other._hosts), self._plain and other._plain)

    def admits(self, host: str | None, secure: bool) -> bool:
        """Whether a secret bound to these hosts may be sent to ``host``,
        the host of a request's URL as it is written, over ``https`` where
        ``secure`` says so and over plain ``http`` otherwise. ``None`` is a
        URL with no host that every reader of it finds."""
        return misdirected(self, None, host, secure) is None

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Bound):
            return NotImplemented
        return (self._hosts, self._plain) == (other._hosts, other._plain)

    def __hash__(self) -> int:
        return hash((self._hosts, self._plain))

    @shown
    def __repr__(self) -> str:
        return f"Bound({list(self._hosts)!r}){'.over_plain()' if self._plain else ''}"


def misdirected(bound: Bound, name: str | None, host: str | None, secure: bool) -> Misdirected | None:
    """Why the secret named ``name`` and bound to ``bound`` may not be sent
    to ``host``, or ``None`` where it may: the one judgement every check of
    a bound secret makes. The host is read first, so a request over plain
    ``http`` to a host that is not listed is refused for the host."""
    with Refusing({}):
        read = None if host is None else native.secret_host(whole(host))
    if read is None:
        return Misdirected(MisdirectedKind.HOSTLESS, name, None)
    if read not in bound.hosts:
        return Misdirected(MisdirectedKind.UNLISTED, name, read)
    if secure or bound.takes_plain:
        return None
    return Misdirected(MisdirectedKind.PLAIN, name, read)


@final
@dataclass(frozen=True, slots=True)
class Carried:
    """A bound secret that something carries, by its name and its hosts
    alone: what a request keeps of a secret written into a part of it that
    holds no secret as a value of its own, such as a body that is bytes.
    It holds no value, so it can be shown."""

    name: str | None
    """The name the secret's configuration gives it, where it has one."""
    bound: Bound
    """The hosts the secret may be sent to."""

    def misdirected(self, host: str | None, secure: bool) -> Misdirected | None:
        """Why the secret may not be sent to ``host`` over ``https``, where
        ``secure`` says so, or plain ``http``, or ``None`` where it may, as
        :meth:`Secret.misdirected` answers for the secret itself."""
        return misdirected(self.bound, self.name, host, secure)
