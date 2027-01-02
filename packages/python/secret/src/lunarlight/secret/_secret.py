"""A secret's value and a text that holds secrets, each shown as its
redaction wherever Python would show a value."""

from __future__ import annotations

import hashlib
import hmac
import re
from collections.abc import Callable, Iterable, Sequence
from datetime import datetime
from typing import Any, Final, NamedTuple, NoReturn, final

from lunarlight_native import shown

from ._bound import Bound, Carried, Misdirected, misdirected

REDACTED: Final = "[REDACTED]"
"""What is shown in place of a secret's value, in every language."""

REDACTED_PREFIX: Final = "[REDACTED"
"""What every redaction opens with, named or not: what a scan for a place a
value was taken out looks for, and what a text already redacted is told
by."""

STAND_IN: Final = "stand-in"
"""The value a stand-in holds (:meth:`Secret.stand_in`): plain enough for
every rule a credential is held to, printable ASCII with no white space, a
``Bearer`` token and a header's value, and plainly no credential, so a
request written with it is written as a real one is and could reach
nothing."""

NAMED: Final = "[REDACTED:"
"""What a named secret is shown opening with, before its name and a ``]``:
:data:`REDACTED_PREFIX` and a ``:``."""

_HALVES: Final = re.compile("[\ud800-\udfff]")
"""Half of a character, which a text in Python may hold and UTF-8 does not."""


def redaction(name: str | None) -> str:
    """How a secret named ``name`` is shown: ``[REDACTED:NAME]``, with the
    name as it is, or ``[REDACTED]`` where it has no name. It is what
    :meth:`Secret.redacted` answers, for a caller that writes a redaction by
    a name it holds no secret of."""
    return REDACTED if name is None else f"{NAMED}{name}]"


def instant(moment: datetime) -> datetime:
    """``moment``, refused with a ``ValueError`` where it has no offset from
    UTC, as every package reads an instant: which instant it is cannot be
    told. A zone that names no offset for it leaves it as naive as no zone
    does, so the offset is what is asked, not the zone. What is no
    ``datetime`` is refused with a ``TypeError``."""
    if not isinstance(moment, datetime):
        raise TypeError("an instant is a datetime")
    if moment.utcoffset() is None:
        raise ValueError("a moment without a time zone is no instant")
    return moment


def _held(value: bytes) -> Callable[[], bytes]:
    """``value`` held in a function's closure rather than in an attribute,
    so nothing that walks an object's attributes, ``vars``, ``dir`` or
    ``inspect.getmembers``, shows it."""
    return lambda: value


def _refused(kind: str) -> NoReturn:
    raise TypeError(f"a {kind} is not pickled: pickle what its expose() answers, where it must be")


class _Redacted:
    """What every type that holds a secret shares: it is shown as its
    redaction, and it is neither pickled nor copied into another object."""

    __slots__ = ()

    def redacted(self) -> str:
        """How it is shown: every subclass says."""
        raise NotImplementedError

    @shown
    def __repr__(self) -> str:
        return self.redacted()

    def __str__(self) -> str:
        return self.redacted()

    def __format__(self, spec: str) -> str:
        return format(self.redacted(), spec)

    def __reduce_ex__(self, protocol: object) -> NoReturn:
        _refused(type(self).__name__)

    def __reduce__(self) -> NoReturn:
        _refused(type(self).__name__)

    def __getstate__(self) -> NoReturn:
        _refused(type(self).__name__)

    def __copy__(self) -> Any:
        return self

    def __deepcopy__(self, memo: object) -> Any:
        return self


@final
class Secret(_Redacted):
    """A secret's value, with the name its configuration gives it where it
    has one, and when it stops being good where it is issued for a time.

    The value is a text or bytes: a raw key, such as a vendor's signing key
    that is no text, is held as the bytes it is, and a text as its UTF-8. It
    leaves through :meth:`expose`, as text, and :meth:`expose_bytes`, as
    bytes, and nothing else. Where the code that reads it says which hosts
    it is for (:meth:`only_to`), it carries them, and :meth:`misdirected`
    says why a request to any other is not sent.

    :raises ValueError: where a text holds half of a character, as an
        environment variable that is no UTF-8 reads in Python. No engine is
        handed such a text, and Python's own error of it carries all of it.
        A key that is no text is handed as ``bytes``.
    """

    __slots__ = ("_bound", "_expires", "_name", "_text", "_value")

    _bound: Bound | None
    _expires: datetime | None
    _name: str | None
    _text: bool
    _value: Callable[[], bytes]

    def __init__(self, value: str | bytes, name: str | None = None) -> None:
        # The value is let go of before each refusal, so the frame a reporter
        # shows the locals of holds nothing of it.
        if not isinstance(value, str | bytes):
            del value
            raise TypeError("a secret's value is a str or bytes")
        if name is not None and not isinstance(name, str):
            del value
            raise TypeError("a secret's name is a str")
        if isinstance(value, str):
            if _HALVES.search(value) is not None:
                del value
                raise ValueError("a secret's value holds half of a character, which is no text in UTF-8")
            object.__setattr__(self, "_value", _held(value.encode()))
            object.__setattr__(self, "_text", True)
        else:
            # Whether the bytes are a text is asked once, here, so that
            # nothing after it decodes a value only to learn that it is none.
            try:
                value.decode()
            except UnicodeDecodeError:
                object.__setattr__(self, "_text", False)
            else:
                object.__setattr__(self, "_text", True)
            object.__setattr__(self, "_value", _held(bytes(value)))
        object.__setattr__(self, "_name", name)
        object.__setattr__(self, "_expires", None)
        object.__setattr__(self, "_bound", None)

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a Secret is shown one way, which a subclass could change")

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError("a Secret is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError("a Secret is not changed")

    @classmethod
    def of(cls, value: str | bytes) -> Secret:
        """A secret with no name."""
        return cls(value)

    @classmethod
    def named(cls, name: str, value: str | bytes) -> Secret:
        """The secret ``name``, whose value is ``value``."""
        return cls(value, name)

    @classmethod
    def stand_in(cls, name: str) -> Secret:
        """A stand-in for the secret ``name``, for what writes a request it
        never sends, such as a dry run or a preview: its value is
        :data:`STAND_IN`, so a header written from it is written as one
        from the real secret would be, where an empty value would leave a
        header that cannot be written (``Bearer`` and nothing). It is shown
        by its name, as the real secret is."""
        return cls(STAND_IN, name)

    @property
    def name(self) -> str | None:
        """What the configuration calls it, or ``None``. It is shown wherever
        the value would be, so it is never a part of the secret itself."""
        return self._name

    def with_name(self, name: str) -> Secret:
        """The same secret under the name ``name``: its value, when it
        expires and the hosts it is bound to are kept, and it is shown by
        the new name."""
        if not isinstance(name, str):
            raise TypeError("a secret's name is a str")
        held = Secret(self._value(), name)
        object.__setattr__(held, "_expires", self._expires)
        object.__setattr__(held, "_bound", self._bound)
        return held

    def with_expires(self, at: datetime) -> Secret:
        """The same secret, good until ``at`` and not from then on: a
        credential issued for a time, such as a token minted for an hour.
        The instant is no secret, and :attr:`expires` answers it, but the
        secret is shown by its name alone, as every secret is. ``at`` has a
        time zone: one without is refused with a ``ValueError``."""
        held = self.derived(self._value())
        object.__setattr__(held, "_expires", instant(at))
        return held

    def only_to(self, hosts: Iterable[str]) -> Secret:
        """The same secret, sent only to ``hosts``, each a host name or an
        address, over ``https``: said by the code that reads the secret,
        which knows the service it is for, so that a URL changed in the
        configuration cannot take the secret elsewhere. A secret bound
        before is narrowed, as :meth:`bound_to` narrows it.

        :raises BoundError: where an entry is not a host on its own, naming
            its place and never the entry.
        """
        return self.bound_to(Bound(hosts))

    def bound_to(self, bound: Bound) -> Secret:
        """The same secret, sent only where ``bound`` lets it go, and only
        where what it was bound to before lets it go too: a secret bound a
        second time is narrowed, and nothing widens a binding or takes it
        off. When it expires is kept."""
        if not isinstance(bound, Bound):
            raise TypeError("a secret is bound to a Bound")
        held = Secret(self._value(), self._name)
        object.__setattr__(held, "_expires", self._expires)
        object.__setattr__(held, "_bound", bound if self._bound is None else self._bound.narrowed(bound))
        return held

    @property
    def bound(self) -> Bound | None:
        """The hosts it may be sent to, where it is bound to any. A secret
        bound to none may be sent anywhere."""
        return self._bound

    def derived(self, value: str | bytes) -> Secret:
        """A secret whose value is ``value``, made from this one: its
        encoding, a signature made with it or the text it is written into.
        It keeps this secret's name, so whatever shows the value names the
        secret it came from, and the hosts this secret is bound to, so what
        is made from a bound secret goes where the secret may and nowhere
        else. When this secret expires is not kept: what is made from it is
        good for as long as its own maker says."""
        held = Secret(value, self._name)
        object.__setattr__(held, "_bound", self._bound)
        return held

    def carried(self) -> Carried | None:
        """The secret as something that holds its value in bytes of its own
        carries it: its name and its hosts, without its value. ``None``
        where it is bound to no hosts, since there is nothing to hold it
        to."""
        return None if self._bound is None else Carried(self._name, self._bound)

    def misdirected(self, host: str | None, secure: bool) -> Misdirected | None:
        """Why the secret may not be sent to ``host``, the host of a
        request's URL as it is written, over ``https`` where ``secure`` says
        so and over plain ``http`` otherwise; or ``None`` where it may, as
        it always may where it is bound to no hosts. ``None`` for ``host``
        is a URL with no host that every reader of it finds, which a bound
        secret is not sent to. It names the secret and the host, and never
        the value."""
        return None if self._bound is None else misdirected(self._bound, self._name, host, secure)

    @property
    def expires(self) -> datetime | None:
        """When it stops being good, where it was issued for a time."""
        return self._expires

    def expired_at(self, now: datetime) -> bool:
        """Whether it is no longer good at ``now``: from the instant it
        expires on, that instant included, as a token valid until a time is
        refused at it. A secret issued for no time never expires. ``now``
        has a time zone: one without is refused with a ``ValueError``."""
        at = instant(now)
        return self._expires is not None and at >= self._expires

    def expose(self) -> str:
        """The value as text, for the code that sends it and nothing else.

        :raises ValueError: where the value is bytes that are no text in
            UTF-8, which :meth:`expose_bytes` answers. The error says nothing
            of them.
        """
        if not self._text:
            raise ValueError("a secret's value is no text in UTF-8: expose_bytes() answers it")
        return self._value().decode()

    def expose_bytes(self) -> bytes:
        """The value as bytes, a text's as its UTF-8, for the code that sends
        it and nothing else: what a key that is no text is read by."""
        return self._value()

    def redacted(self) -> str:
        """``[REDACTED:NAME]``, or ``[REDACTED]`` where it has no name."""
        return redaction(self._name)

    def same_as(self, other: Secret) -> bool:
        """Whether ``other`` has the same name, the same expiry, the same
        hosts it is bound to and the same value. The values are compared
        first, whatever else differs, as the SHA-256 of each, every byte
        whatever the first difference, so the time taken tells neither where
        the two differ nor how long either is."""
        # No frame of Python's own holds a value as the digests are made.
        mine = hashlib.sha256(self._value()).digest()
        theirs = hashlib.sha256(other._value()).digest()
        same = hmac.compare_digest(mine, theirs)
        return same and (self._name, self._expires, self._bound) == (other._name, other._expires, other._bound)

    def matches(self, presented: str | bytes) -> bool:
        """Whether ``presented``, such as a token that came with a request,
        is the value, a text compared as its UTF-8. The SHA-256 of each is
        compared, every byte whatever the first difference, so the time
        taken tells neither where the two differ nor how long the value is.

        The name and the expiry are not asked, since what was presented has
        neither: whether the secret is still good is :meth:`expired_at`'s
        to say."""
        # Half of a character is in no secret, and is compared all the same.
        given = presented.encode(errors="surrogatepass") if isinstance(presented, str) else bytes(presented)
        return hmac.compare_digest(hashlib.sha256(self._value()).digest(), hashlib.sha256(given).digest())


Segment = str | Secret
"""One piece of a :class:`SecretText`: plain text, or a secret."""


@final
class SecretText(_Redacted):
    """A text that may carry secrets, such as a URL or a header value, kept
    as its pieces: it is shown as the plain pieces with each secret's
    redaction between them, and the text with its values leaves only
    through :meth:`expose`."""

    __slots__ = ("_segments",)

    _segments: tuple[Segment, ...]

    def __init__(self, segments: Iterable[Segment] = ()) -> None:
        held = tuple(segments)
        for segment in held:
            if not isinstance(segment, str | Secret):
                raise TypeError("a piece of a SecretText is a str or a Secret")
        object.__setattr__(self, "_segments", held)

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a SecretText is shown one way, which a subclass could change")

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError("a SecretText is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError("a SecretText is not changed")

    @classmethod
    def empty(cls) -> SecretText:
        """The text with nothing in it, to be added to."""
        return cls()

    @classmethod
    def of(cls, value: str | Secret | SecretText) -> SecretText:
        """The text ``value`` is: plain where it is a text, a secret where it
        is a secret."""
        return value if isinstance(value, SecretText) else cls((value,))

    @property
    def segments(self) -> Sequence[Segment]:
        """Its pieces, in their order."""
        return self._segments

    def and_(self, text: str) -> SecretText:
        """The text followed by the plain ``text``."""
        return SecretText((*self._segments, text))

    def and_secret(self, secret: Secret) -> SecretText:
        """The text followed by ``secret``."""
        return SecretText((*self._segments, secret))

    def expose(self) -> str:
        """The text with every secret's value, for the code that sends it and
        nothing else.

        :raises ValueError: where a secret of it holds bytes that are no
            text, as :meth:`Secret.expose` does.
        """
        return "".join(segment.expose() if isinstance(segment, Secret) else segment for segment in self._segments)

    def redacted(self) -> str:
        """The text with every secret redacted."""
        return self.redacted_with(Secret.redacted)

    def without_credentials(self) -> str:
        """The text of a URL as a log or an error shows it: each secret as
        the bare marker, and then every place a URL can carry a credential
        in withheld, as the module's ``without_credentials`` withholds them:
        the whole query, the login in front of the host, a fragment of
        parameters and a path segment that is a key.

        A piece is plain because the caller called it so, and a URL is where
        a credential is called so by mistake. So a type that holds a URL
        shows it by this, and ``redacted``, which writes every plain piece as
        it is, is for a text that is no URL. No secret is written by its
        name: ``API_TOKEN`` in a path would read as announcing the segment
        after it. The text is read as a URL whatever it looks like, so one
        without its scheme loses the same places."""
        # The withholder is written over this module's types, so it is read
        # when it is asked and not as this module is.
        from ._withheld import url_without_credentials

        return url_without_credentials(self.redacted_with(lambda _: REDACTED))

    def redacted_with(self, stand_in: Callable[[Secret], str]) -> str:
        """The text with what ``stand_in`` answers for each secret written in
        its place, and every plain piece as it is."""
        return "".join(stand_in(segment) if isinstance(segment, Secret) else segment for segment in self._segments)

    def secrets(self) -> list[Secret]:
        """The secrets of the text, in their order."""
        return [segment for segment in self._segments if isinstance(segment, Secret)]

    def carried(self) -> list[Carried]:
        """The bound secrets of the text, each by its name and its hosts
        alone, in their order: what a request keeps of a text it writes out
        as bytes, so that the bytes are held to where their secrets may
        go."""
        return [held for held in (secret.carried() for secret in self.secrets()) if held is not None]

    def bound(self) -> Bound | None:
        """Where the whole text may be sent: what every bound secret in it
        lets through, narrowed to what all of them do. ``None`` where none
        of its secrets is bound, and the text may go anywhere. It is the
        binding of a secret made from the whole text, as ``whole`` and
        ``derived`` make one."""
        held: Bound | None = None
        for carried in self.carried():
            held = carried.bound if held is None else held.narrowed(carried.bound)
        return held

    def whole(self) -> Secret:
        """The whole text as one secret: its plain pieces and the values of
        its secrets, under the name and held to the hosts that ``derived``
        gives what is made from it. It is for a text no part of which may be
        shown, such as an address whose path is a credential too."""
        return self.derived(self.expose())

    def derived(self, value: str | bytes) -> Secret:
        """A secret whose value is ``value``, made from the whole text, such
        as a URL spelled again. It is held to the hosts every bound secret of
        the text may go to, so what is made from the text goes where the text
        may and nowhere else. It keeps the name of the one bound secret of
        the text, so that a refusal still says which secret it is, and where
        none is bound the name of the one secret. Of several, no one name is
        the right one, and it has none. When a secret of the text expires is
        not kept, as ``Secret.derived`` does not keep it."""
        bound = self.bound()
        names = [secret.name for secret in self.secrets() if bound is None or secret.bound is not None]
        made = Secret(value, names.pop() if len(names) == 1 else None)
        return made if bound is None else made.bound_to(bound)

    def holds_secret(self) -> bool:
        """Whether any piece of the text is a secret, whatever its value."""
        return any(isinstance(segment, Secret) for segment in self._segments)


class HoldsSecret(_Redacted):
    """What a class is made from a secret extends, such as a key read from
    one, to be shown only as that secret: its ``repr``, ``str`` and format
    are the secret's redaction, it is not pickled, and the secret leaves
    only through a method of the class's own whose name starts with
    ``expose``, which reads it with :meth:`_expose_secret`.

    A subclass keeps what it holds in ``__slots__`` of its own, and holds
    nothing else that shows the secret.
    """

    __slots__ = ("_HoldsSecret__secret",)

    # The slot is the mangled name, and a type checker reads the name as
    # the class body writes it.
    __secret: Secret

    def __init__(self, secret: Secret) -> None:
        if not isinstance(secret, Secret):
            raise TypeError("what holds a secret is made from a Secret")
        object.__setattr__(self, "_HoldsSecret__secret", secret)

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError(f"a {type(self).__name__} is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError(f"a {type(self).__name__} is not changed")

    def name(self) -> str | None:
        """The name of the secret it was read from, where it has one."""
        return self.__secret.name

    def redacted(self) -> str:
        """How it is shown wherever its secret would be: the redaction of the
        secret it was read from."""
        return self.__secret.redacted()

    def _expose_secret(self) -> Secret:
        """The secret it holds, for the class that extends it, and nothing
        else."""
        return self.__secret


class _Run(NamedTuple):
    """What is taken out of a text as one: values that overlap."""

    start: int
    end: int
    """Where it ends before."""
    rank: int
    """Which of the secrets, the longest first, it is written as."""


def without_secrets(text: str, secrets: Iterable[Secret], stand_in: Callable[[Secret], str]) -> str:
    """``text`` with the value of each of ``secrets`` replaced by what
    ``stand_in`` answers for it, wherever it stands. A secret whose value is
    empty is passed over, and so is one whose value is no text, which no
    text holds.

    Where values overlap in the text, two secrets or one secret twice, the
    run they cover together is taken out whole as one stand-in, so no end of
    either is left in clear. It is the stand-in of the longest of them,
    counted in bytes of UTF-8, and of two as long the one handed over first.
    Values that only touch are each taken out on their own. The text is read
    once, and a stand-in is never read again.
    """
    held = [secret for secret in secrets if secret._text and secret.expose_bytes()]
    held.sort(key=lambda secret: len(secret.expose_bytes()), reverse=True)
    runs: list[_Run] = []
    for at in range(len(text)):
        # Sorted longest first, the first value that starts here reaches
        # furthest and is the one to name.
        found = next((place for place, secret in enumerate(held) if text.startswith(secret.expose(), at)), None)
        if found is None:
            continue
        run = _Run(at, at + len(held[found].expose()), found)
        if runs and at < runs[-1].end:
            last = runs.pop()
            run = _Run(last.start, max(last.end, run.end), min(last.rank, run.rank))
        runs.append(run)
    said: list[str] = []
    kept = 0
    for run in runs:
        said += (text[kept : run.start], stand_in(held[run.rank]))
        kept = run.end
    return "".join((*said, text[kept:]))
