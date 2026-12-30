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
from functools import wraps
from typing import Any, Final, NamedTuple, TypeVar

from lunarlight_native import _native
from lunarlight_native._native import Failure

__all__ = [
    "VERSION",
    "Failed",
    "Failure",
    "Fault",
    "Refusal",
    "asked",
    "carried",
    "error",
    "failed",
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
