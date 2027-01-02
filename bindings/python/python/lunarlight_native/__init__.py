"""The engines of Lunarlight, reached through its bridge.

This is the native half of Lunarlight's Python packages, which each build
their own typed values over it: install the package of a component, such as
``lunarlight-redact``, and use that. What crosses here is text, bytes and the
objects the bridge hands out; a call that fails raises :class:`Failure`,
whose arguments are the failure as JSON, ``{"kind", "message", "detail"}``,
and what the engine's error said in no language, ``{"id", "arguments"}`` as
JSON, or ``None``, which its ``said`` reads.
"""

from __future__ import annotations

import json
import re
from collections.abc import Callable, Mapping
from datetime import UTC, datetime, timedelta
from functools import wraps
from types import TracebackType
from typing import Any, Final, NamedTuple, TypeVar

from lunarlight_native import _native
from lunarlight_native._native import Failure

__all__ = [
    "VERSION",
    "Failed",
    "Failure",
    "Fault",
    "Refusal",
    "Refusing",
    "asked",
    "asked_at",
    "carried",
    "error",
    "failed",
    "instant",
    "instant_read",
    "instant_written",
    "kept_until",
    "moment_of",
    "require",
    "shown",
    "whole",
]

VERSION: Final = "0.0.0"
"""The version of this build. A package refuses a build of another version."""


class Failed(NamedTuple):
    """A :class:`Failure` read: its kind, the name every language shares;
    its message, which names no secret it was given; what else it says, by
    name; and what the engine's error said in no language, for a caller that
    says it in a language of its own: its message's ``id`` and its
    ``arguments``, each private one ``None``, or ``None`` where it is said in
    words alone."""

    kind: str
    message: str
    detail: dict[str, Any]
    said: dict[str, Any] | None = None


def failed(failure: Failure) -> Failed:
    """What ``failure`` says, read from the JSON it carries."""
    told = json.loads(failure.args[0])
    return Failed(told["kind"], told["message"], told["detail"], failure.said)


class Refusal(Exception):
    """What every refusal of Lunarlight's packages is, whichever component
    raised it: its ``kind`` is the name of what is wrong, the one
    ``snake_case`` name every language shares, so that one handler catches
    any of them and matches on it. One of the engine's failure keeps what
    the engine's error said in no language too, for a caller that says it in
    a language of its own."""

    kind: str
    """The name of what is wrong, the same in every language."""

    said: dict[str, Any] | None = None
    """What the engine's error said, as :attr:`Failure.said` has it, or
    ``None`` where the error is said in words alone, or the exception was
    raised by the caller's own code."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


class Fault(Refusal, RuntimeError):
    """The library broke off where it panicked: a fault of its own, which no
    input should cause, and which is reported rather than taken down with
    the process. Its kind is ``fault``."""

    def __init__(self, message: str) -> None:
        super().__init__("fault", message)


_Shown = TypeVar("_Shown")
"""A type of a package that shows itself."""


def shown(written: Callable[[_Shown], str]) -> Callable[[_Shown], str]:
    """The ``__repr__`` ``written``, of an object that may be asked before it
    is whole: it then says its type and that it is not made.

    A constructor that refuses leaves its object among the locals of its
    frame, and a reporter that shows those asks each for its ``repr``. One
    that raised for want of an attribute not set yet would take the place of
    the refusal, as ``traceback`` lets it in Python 3.11.
    """

    @wraps(written)
    def told(held: _Shown) -> str:
        try:
            return written(held)
        except AttributeError:
            return f"{type(held).__name__}(not made)"

    return told


_Refusal = TypeVar("_Refusal", bound=Refusal)
"""The exception a package makes of a kind of failure of its own."""


def error(
    failure: Failure,
    kinds: Mapping[str, Callable[[Failed], _Refusal]],
    *,
    default: Callable[[Failed], _Refusal] | None = None,
) -> _Refusal | Fault | ValueError:
    """The exception a package raises for ``failure``: the one ``kinds``
    makes of its kind, a :class:`Fault` where the library panicked, a
    ``ValueError`` where the request itself could not be read, which a
    package's own types keep from happening, and the one ``default`` makes
    of any other kind, or a ``ValueError`` where it is not given. Every
    package raises what it refuses through this one place, which gives each
    exception of its own the :attr:`Refusal.said` of ``failure``."""
    said = failed(failure)
    made = kinds.get(said.kind)
    if made is None:
        if said.kind == "fault":
            return Fault(said.message)
        if said.kind == "request" or default is None:
            return ValueError(said.message)
        made = default
    refusal = made(said)
    refusal.said = said.said
    return refusal


class Refusing:
    """What a package makes each of its calls in, ``with refusing:``, so
    that a failure of the engine's is raised as :func:`error` makes one, and
    :class:`Failure` leaves no package. The call is made in the caller's own
    frame: none of this one holds what it is handed, which may be a secret.

    A number past what the engine counts, which Python refuses before the
    engine is called, is a ``ValueError`` as well. An ``OverflowError`` of
    the caller's own code, such as the client a request is sent with, is its
    own and is let out as it is.
    """

    __slots__ = ("_default", "_kinds")

    def __init__(
        self,
        kinds: Mapping[str, Callable[[Failed], Refusal]],
        *,
        default: Callable[[Failed], Refusal] | None = None,
    ) -> None:
        self._kinds = kinds
        self._default = default

    def __enter__(self) -> None:
        """Nothing: it holds nothing of a call, so one serves every call."""

    def __exit__(
        self, kind: type[BaseException] | None, raised: BaseException | None, trace: TracebackType | None
    ) -> None:
        if isinstance(raised, Failure):
            raise error(raised, self._kinds, default=self._default) from None
        # What Python refuses to hand the engine is raised where the call is
        # made, and has no frame below it.
        if isinstance(raised, OverflowError) and trace is not None and trace.tb_next is None:
            raise ValueError("a number is negative or larger than the engine counts") from None


def carried() -> dict[str, str]:
    """The components this build carries, and the parts of them that are
    features of their own, each with its version."""
    versions: dict[str, str] = json.loads(_native.versions())
    return versions


def require(component: str, version: str) -> None:
    """Refuses this build where it does not carry ``component`` at
    ``version``, the version of the package that asks: a package answers
    only with the engine of its own release.

    :raises ImportError: where the build leaves the component out, or
        carries it at another version.
    """
    found = carried().get(component)
    if found is None:
        raise ImportError(f"lunarlight-native {VERSION} is built without {component}")
    if found != version:
        raise ImportError(f"lunarlight-native carries {component} {found}, and this package is {version}")


_EPOCH: Final = datetime(1970, 1, 1, tzinfo=UTC)
_MILLISECOND: Final = timedelta(milliseconds=1)

_LAST: Final = 253_402_207_200_999
"""The last instant the engine holds, in milliseconds since the Unix epoch:
a ``datetime`` holds some hours past it, and none before the first."""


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


def asked_at(moment: datetime) -> int:
    """The instant ``moment``, which something is asked at, such as the one a
    clock tells, as the engine is handed one: in whole milliseconds since the
    Unix epoch, a part of one cut toward the past, as in every language. One
    past the last the engine holds is the engine's to refuse, as a
    ``request``."""
    return (instant(moment) - _EPOCH) // _MILLISECOND


def kept_until(moment: datetime) -> int:
    """The same of an instant something is kept until, such as the one a
    secret expires at: a part of a millisecond is cut to the next one, so
    that nothing is forgotten early, and one past the last the engine holds
    is the last."""
    return min(-((_EPOCH - instant(moment)) // _MILLISECOND), _LAST)


def moment_of(milliseconds: int) -> datetime:
    """The instant ``milliseconds`` after the Unix epoch, in UTC.

    :raises ValueError: for one before the year 1, which the engine holds and
        no ``datetime`` does.
    """
    try:
        return _EPOCH + timedelta(milliseconds=milliseconds)
    except OverflowError:
        raise ValueError("an instant before the year 1 is none a datetime holds") from None


def instant_written(moment: datetime) -> dict[str, int]:
    """:func:`asked_at` as a request writes it in JSON."""
    return {"milliseconds": asked_at(moment)}


def instant_read(written: Mapping[str, int]) -> datetime:
    """:func:`moment_of` an instant as an answer writes it in JSON."""
    return moment_of(written["milliseconds"])


_HALVES: Final = re.compile("[\ud800-\udfff]")


def whole(text: str) -> str:
    """``text`` with ``U+FFFD`` for each half of a character, which no engine
    can be handed, as every binding reads bytes that are no UTF-8. An
    environment variable or a file's name that is no UTF-8 holds one in
    Python, whose own error of such a text carries all of it."""
    return _HALVES.sub("\ufffd", text)


def asked(step: object, answer: Callable[[dict[str, Any]], dict[str, Any]]) -> object:
    """The answer of an operation that may ask the host, once ``answer`` has
    answered each question it asks.

    ``step`` is what the operation answered: its answer, or a ``Task``. Each
    question is JSON, ``{"port", "call", …}``, read into a dict, and
    ``answer`` answers it with ``{"ok": …}`` or ``{"error": "<kind>"}``.
    """
    task = getattr(_native, "Task", None)
    while task is not None and isinstance(step, task):
        step = step.answer(json.dumps(answer(json.loads(step.question))))
    return step
