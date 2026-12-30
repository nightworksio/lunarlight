"""A problem as its RFC 9457 document, with the code a registry declares for
it, problems said once with how often they came, and how often to try again
and how long to wait in between, with the engine of the Rust crate
``lunarlight-problem``, reached through ``lunarlight-native``.

A :class:`Problem` says what happened, what it means and what there is to do
about it, under a code :class:`Declared` once for the application.
:func:`document` writes it as what an API answers, beside the exit code of a
process that ends on it, :func:`folded` says each of a list of problems once,
:func:`explained` answers whether a declaration explains its code, and
:meth:`Retry.after` whether to try again and after how long.

A problem's ``detail`` is for whoever runs the service, and is in no
document. A credential in it, or in the place where something is done, is
withheld by the engine as it writes the document, and not before. So a
problem, and whatever is made of one, prints without the texts it was given:
``Problem(ACME_E0001, detail, members=[trace_id])``.
"""

from __future__ import annotations

import json
import re
from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from datetime import timedelta
from enum import StrEnum
from operator import itemgetter
from typing import Any, Final, NamedTuple, final

import lunarlight_native
from lunarlight_native import Failure, Fault, Refusal, whole
from lunarlight_native import _native as native

__all__ = [
    "VERSION",
    "Backoff",
    "Came",
    "Declared",
    "Documented",
    "MemberError",
    "OutOfRange",
    "Problem",
    "Remedy",
    "Retry",
    "Said",
    "Severity",
    "State",
    "Step",
    "Wait",
    "document",
    "explained",
    "folded",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("problem", VERSION)


class _Written(dict[str, Any]):
    """What the engine is handed or answers with, on its way: it prints
    without what it holds, as an error reporter prints the locals of a frame."""

    __slots__ = ()

    def __repr__(self) -> str:
        return "{...}"


class _Answer(str):
    """The text of an answer of the engine's, which prints as a
    :class:`_Written` does."""

    __slots__ = ()

    def __repr__(self) -> str:
        return "'...'"


_MEMBER: Final = re.compile(r"[A-Za-z]\w{0,63}", re.ASCII)
"""A name a document takes for a member."""


class MemberError(Refusal, ValueError):
    """An extension member a problem does not take, by the ``kind`` that says
    why: ``name``, ``reserved``, ``repeated``, ``too_many``, ``too_long``,
    ``too_deep`` or ``json``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


class OutOfRange(Refusal, ValueError):
    """A draw past the 16 bits a jittered wait is spread by. Its kind is
    ``out_of_range``."""

    def __init__(self, message: str) -> None:
        super().__init__("out_of_range", message)


class Severity(StrEnum):
    """How bad a problem is."""

    ADVISORY = "advisory"
    WARNING = "warning"
    ERROR = "error"
    CRITICAL = "critical"


class State(StrEnum):
    """Where a problem stands with respect to being put right."""

    ACTIONABLE = "actionable"
    """The reader can put it right, where they read of it."""
    GUIDED = "guided"
    """The reader has to act on it somewhere else."""
    REMEDIABLE = "remediable"
    """What raised it can put it right itself, once told to."""
    UNKNOWN = "unknown"
    """Nobody knows how to put it right."""
    SUPPRESSED = "suppressed"
    """The reader said that they know of it."""


class Came(StrEnum):
    """What a step came to."""

    DONE = "done"
    SKIPPED = "skipped"
    FAILED = "failed"
    NOT_REACHED = "not_reached"
    """One before it kept it from being begun."""


@final
@dataclass(frozen=True, slots=True, repr=False)
class Declared:
    """A code as a registry declares it: the ``code``, the HTTP ``status`` it
    answers with, its ``title``, the ``docs`` that say what to do, and the
    ``index`` it is in, the page its anchor is on; with its ``severity``, the
    ``exit`` of a process that ends on it, and what a problem with it
    ``means`` whatever happened in particular, where it says.

    Declare each once, as a constant of the application: the engine keeps
    every declaration it is handed for as long as the process runs, and
    refuses the one past its bound."""

    code: str
    status: int
    title: str
    docs: str
    index: str | None = None
    severity: Severity = Severity.ERROR
    exit: int = 1
    means: str | None = None

    @lunarlight_native.shown
    def __repr__(self) -> str:
        return f"Declared({self.code})"

    def _written(self) -> _Written:
        written = _Written(
            code=whole(self.code),
            status=self.status,
            title=whole(self.title),
            docs=whole(self.docs),
            severity=Severity(self.severity).value,
            exit=self.exit,
        )
        if self.index is not None:
            written["index"] = whole(self.index)
        if self.means is not None:
            written["means"] = whole(self.means)
        return written


@final
@dataclass(frozen=True, slots=True, repr=False)
class Remedy:
    """Something else to do about a problem: the ``action``, and the ``place``
    it is done, a command, a page or a setting, where it names one. It prints
    without either."""

    action: str
    place: str | None = None

    @lunarlight_native.shown
    def __repr__(self) -> str:
        return "Remedy()" if self.place is None else "Remedy(place)"

    def _written(self) -> _Written:
        written = _Written(action=whole(self.action))
        if self.place is not None:
            written["place"] = whole(self.place)
        return written


@final
@dataclass(frozen=True, slots=True, repr=False)
class Step:
    """One step of the work a problem ended: its ``name``, what it ``came``
    to, ``because`` of what, a word of the application's own, and whether
    what it did is ``lasting``, as going back does not undo it. It prints as
    what it came to alone."""

    name: str
    came: Came
    because: str | None = None
    lasting: bool = False

    @lunarlight_native.shown
    def __repr__(self) -> str:
        return f"Step({self.came.value if isinstance(self.came, Came) else '?'})"

    def _written(self) -> _Written:
        written = _Written(name=whole(self.name), came=Came(self.came).value, lasting=self.lasting)
        if self.because is not None:
            written["because"] = whole(self.because)
        return written


@final
@dataclass(frozen=True, slots=True, kw_only=True, repr=False)
class Problem:
    """A problem: its code as ``declared``, ``what`` happened, what it
    ``means``, and what there is ``todo`` about it, done at ``todo_at`` where
    that is a place of its own.

    ``detail`` is for whoever runs the service; with ``marking_detail`` the
    document says that there is one, and never what it says. ``retry_after``
    is how long until it is worth trying again, ``cause`` the problem it came
    of, ``state`` where it stands, ``remedies`` what else there is to do, the
    most likely first, and ``steps`` what each step of the work it ended came
    to. ``members`` are its extension members, each a name and the text of
    one JSON value, which the document writes after its own, in their
    order.

    It prints as its code, whether it has a detail and the names of its
    members, and shows no text it was given: any may hold a credential."""

    declared: Declared
    what: str
    means: str
    todo: str
    detail: str | None = None
    retry_after: timedelta | None = None
    cause: Problem | None = None
    state: State = State.ACTIONABLE
    todo_at: str | None = None
    remedies: Sequence[Remedy] = ()
    steps: Sequence[Step] = ()
    marking_detail: bool = False
    members: Sequence[tuple[str, str]] = ()

    @lunarlight_native.shown
    def __repr__(self) -> str:
        shown = [self.declared.code]
        if self.detail is not None:
            shown.append("detail")
        if self.members:
            # What a document takes for no name may be a value in its place.
            names = [name if _MEMBER.fullmatch(name) else "?" for name in map(itemgetter(0), self.members)]
            shown.append(f"members=[{', '.join(names)}]")
        return f"Problem({', '.join(shown)})"

    def _written(self) -> _Written:
        """The problem as the engine reads one. No local here is a text of
        it, which a reporter that shows the locals of a frame would show."""
        written = _Written(
            declared=self.declared._written(),
            what=whole(self.what),
            means=whole(self.means),
            todo=whole(self.todo),
        )
        if self.state is not State.ACTIONABLE:
            written["state"] = State(self.state).value
        if self.remedies:
            written["remedies"] = [remedy._written() for remedy in self.remedies]
        if self.steps:
            written["steps"] = [step._written() for step in self.steps]
        if self.marking_detail:
            written["marking_detail"] = True
        if self.members:
            written["members"] = list(map(list, self.members))
        if self.retry_after is not None:
            written["retry_after_ms"] = _millis(self.retry_after)
        if self.cause is not None:
            written["cause"] = self.cause._written()
        if self.detail is not None:
            written["detail"] = whole(self.detail)
        if self.todo_at is not None:
            written["todo_at"] = whole(self.todo_at)
        return written


def _millis(wait: timedelta) -> int:
    """``wait`` in whole milliseconds, none where it is past."""
    return max(wait // timedelta(milliseconds=1), 0)


def _raised(failure: Failure) -> MemberError | Fault | ValueError:
    return lunarlight_native.error(failure, {}, default=lambda said: MemberError(said.kind, said.message))


class Documented(NamedTuple):
    """A problem as what an API answers: the ``document``, the text of RFC
    9457's JSON, byte for byte as every language writes it, for a body of
    ``application/problem+json``; and the ``exit`` of a process that ends on
    it. It prints as how long the document is, whose members hold whatever the
    application put in."""

    document: str
    exit: int

    def __repr__(self) -> str:
        return f"Documented({len(self.document)} characters, exit={self.exit})"


_OPENS: Final = '{"document":'
_BETWEEN: Final = ',"exit":'


def document(problem: Problem) -> Documented:
    """``problem`` as its document, and the exit code it calls for.

    :raises MemberError: where it has a member a document does not take.
    :raises ValueError: where its code, or its cause's, does not explain
        itself or names no index, or the engine keeps no more codes.
    """
    try:
        answer = _Answer(native.problem_document(json.dumps(problem._written())))
    except Failure as failure:
        raise _raised(failure) from None
    # The document is the text the engine wrote, which reading it as JSON
    # and writing it again would change, and the exit code comes last.
    ends = answer.rindex(_BETWEEN)
    return Documented(answer[len(_OPENS) : ends], int(answer[ends + len(_BETWEEN) : -1]))


class Said(NamedTuple):
    """A problem said once: its ``code`` and ``what`` happened, how many
    ``times`` it came, and that in words, ``said``, or ``None`` where it came
    once. It prints as its code and how many times."""

    code: str
    what: str
    times: int
    said: str | None

    def __repr__(self) -> str:
        return f"Said({self.code}, times={self.times})"


def folded(problems: Iterable[Problem]) -> list[Said]:
    """``problems``, each said once, in the order they first came. Two are
    the same where their code and what happened are.

    :raises MemberError: as :func:`document` does.
    :raises ValueError: as :func:`document` does.
    """
    try:
        answer = _Answer(native.problem_folded(json.dumps([problem._written() for problem in problems])))
    except Failure as failure:
        raise _raised(failure) from None
    said = json.loads(answer, object_hook=_Written)
    return [Said(one["code"], one["what"], one["times"], one["said"]) for one in said]


def explained(declared: Declared) -> bool:
    """Whether what ``declared`` declares about its code explains it, and its
    exit is a failure's: what a test of an application asks of each code it
    declares. The index is no part of the question."""
    written = declared._written()
    written.pop("index", None)
    try:
        return native.problem_explained(json.dumps(written))
    except Failure as failure:
        raise lunarlight_native.error(failure, {}) from None


@final
@dataclass(frozen=True, slots=True, kw_only=True)
class Backoff:
    """The waits between tries: the ``first``, doubled each time up to the
    ``longest``, and with ``jitter`` spread over the half below it, so that
    clients that failed together do not come back together."""

    first: timedelta = timedelta(milliseconds=200)
    longest: timedelta = timedelta(milliseconds=(1 << 53) - 1)
    jitter: bool = False


class Wait(NamedTuple):
    """What a retry comes to: ``wait``, how long until the next try, or
    ``None`` where it is given up, and ``said``, how a failure given up on
    after several tries reads."""

    wait: timedelta | None
    said: str | None


@final
@dataclass(frozen=True, slots=True)
class Retry:
    """How often to try, ``attempts`` in all, and the :class:`Backoff` to wait
    in between."""

    attempts: int = 3
    backoff: Backoff = Backoff()

    def after(self, attempt: int, draw: int | None = None) -> Wait:
        """What it comes to after ``attempt`` tries failed. ``draw`` spreads a
        jittered wait: a random number of 16 bits, such as
        ``secrets.randbits(16)``, without which it is not spread.

        :raises OutOfRange: for a draw past 16 bits.
        :raises ValueError: for a count that is negative or past 32 bits.
        """
        backoff = self.backoff
        retry = {
            "attempts": self.attempts,
            "backoff": {
                "first_ms": _millis(backoff.first),
                "longest_ms": _millis(backoff.longest),
                "jitter": backoff.jitter,
            },
        }
        try:
            answer = native.problem_retry(json.dumps({"retry": retry, "attempt": attempt, "draw": draw}))
        except Failure as failure:
            raise lunarlight_native.error(failure, {"out_of_range": lambda said: OutOfRange(said.message)}) from None
        said = json.loads(answer)
        wait = said["wait_ms"]
        return Wait(None if wait is None else timedelta(milliseconds=wait), said["said"])
