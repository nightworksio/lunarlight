"""A doctor's report, from what its checks found: for a person, for a
program and for a CI, with the engine of the Rust crate
``lunarlight-doctor``, reached through ``lunarlight-native``.

A :class:`Check` is one check and what it found: how it came out, a
:class:`Status`, what it means and what to do about it, the
:class:`Location` it points at and the :class:`Evidence` it saw. A
:class:`Report` holds the checks of one doctor and renders them seven ways:
as text, as JSON, as GitHub Actions annotations, as a step's summary in
Markdown, as SARIF, as GitLab's Code Quality and as the annotations of a
check run.

What a check saw is a :class:`~lunarlight.secret.SecretText`, and no
rendering shows a secret's value: it is written as its redaction, and a
value that is a credential and nothing else is ``null`` in the JSON.
"""

from __future__ import annotations

import json
from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from enum import StrEnum
from typing import Any, Final, NamedTuple, final

import lunarlight_native
from lunarlight.secret import Lent, Secret, SecretText
from lunarlight_native import Refusing, whole
from lunarlight_native import _native as native

__all__ = [
    "FAILURES",
    "GRADED",
    "STEP_SUMMARY",
    "VERSION",
    "Check",
    "Evidence",
    "ExitCodes",
    "Location",
    "Report",
    "Status",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("doctor", VERSION)

_refusing: Final = Refusing({})

STEP_SUMMARY: Final[int] = native.DOCTOR_STEP_SUMMARY
"""The most bytes a step's summary takes, which :meth:`Report.markdown` is
held to unless a caller asks for less: 1 MiB, as a runner takes one."""


class Status(StrEnum):
    """How a check came out, the worst first."""

    FAIL = "fail"
    WARN = "warn"
    OK = "ok"
    SKIP = "skip"


class ExitCodes(NamedTuple):
    """The codes a process exits with for a report, each from 0 to 255: of
    one with a warning and no failure, and of one with a failure. A report
    that holds, and one whose every check was skipped, is 0."""

    warn: int
    fail: int


FAILURES: Final = ExitCodes(warn=0, fail=1)
"""1 on a failure and 0 otherwise: a warning is read, and does not stop a
pipeline."""

GRADED: Final = ExitCodes(warn=1, fail=2)
"""1 on a warning and 2 on a failure: a pipeline tells the two apart, and
stops on either."""


@final
@dataclass(frozen=True, slots=True)
class Location:
    """Where a finding points: a ``file``, its ``line`` and its ``column``,
    each from 1. With no line it is the file as a whole, and with no column
    the whole line."""

    file: str
    line: int | None = None
    column: int | None = None


@final
@dataclass(frozen=True, slots=True)
class Evidence:
    """One thing a check saw: its ``name``, and its ``value``, ``None`` where
    it was never handed over. A :class:`~lunarlight.secret.Secret` alone or
    in a :class:`~lunarlight.secret.SecretText` is shown as its
    redaction."""

    name: str
    value: str | Secret | SecretText | None = None


@final
@dataclass(frozen=True, slots=True)
class Check:
    """One check, and what it found: its ``id`` and ``title``, how it came
    out, ``what`` it found, what that ``means`` and what ``todo`` about it,
    the ``location`` it points at and the ``evidence`` it saw.

    A check that warns or fails says what it means and what to do, since a
    problem that does not say what to do is a dead end. One written as
    sentences says all three in ``what`` and leaves the other two out.

    ``said`` is the JSON text of the messages its sentences are said by, each
    an ``id`` and its ``arguments`` under ``title``, ``what``, ``means`` or
    ``todo``. The JSON of a report writes them, for a reader that has their
    catalog.
    """

    id: str
    title: str
    status: Status
    what: str
    means: str | None = None
    todo: str | None = None
    location: Location | None = None
    evidence: Sequence[Evidence] = ()
    said: str | None = None


def _written(check: Check, lent: Lent) -> dict[str, Any]:
    """``check`` as the engine reads one, each secret of its evidence added
    to ``lent``."""
    written: dict[str, Any] = {
        "id": whole(check.id),
        "title": whole(check.title),
        "status": Status(check.status).value,
        "what": whole(check.what),
        "evidence": [_seen(seen, lent) for seen in check.evidence],
    }
    if check.means is not None:
        written["means"] = whole(check.means)
    if check.todo is not None:
        written["todo"] = whole(check.todo)
    if check.said is not None:
        written["said"] = check.said
    if check.location is not None:
        at = check.location
        written["location"] = {"file": whole(at.file), "line": at.line, "column": at.column}
    return written


def _seen(seen: Evidence, lent: Lent) -> dict[str, Any]:
    """``seen`` as the engine reads a piece of evidence."""
    if seen.value is None:
        return {"name": whole(seen.name), "value": None}
    pieces = SecretText(
        whole(segment) if isinstance(segment, str) else segment for segment in SecretText.of(seen.value).segments
    )
    return {"name": whole(seen.name), "value": lent.pieces(pieces)}


@final
class Report:
    """What the doctor ``name`` found: its ``checks``, in the order they ran,
    made once and rendered as often as it is asked. Nothing here prints:
    where a rendering goes is the application's choice.

    ``extension`` is the JSON text of the application's own object, kept
    beside the checks: the JSON writes it as ``extension`` and the SARIF as
    its run's ``properties.extension``, as the application wrote it with the
    space between its tokens taken out.

    :raises ValueError: where ``extension`` is not one JSON object with each
        key once, what a check is ``said`` by is no message for a sentence
        it has, or a line or a column is no count. The message quotes nothing
        of what was handed over.
    """

    __slots__ = ("_native",)

    _native: native.Report

    def __init__(self, name: str, checks: Iterable[Check], *, extension: str | None = None) -> None:
        lent = Lent()
        report: dict[str, Any] = {"name": whole(name), "checks": [_written(check, lent) for check in checks]}
        if extension is not None:
            report["extension"] = extension
        with _refusing:
            self._native = native.Report(json.dumps(report), lent.expose(), lent.names())

    @property
    def status(self) -> Status:
        """The worst of its checks', or :attr:`Status.SKIP` where it has no
        check or every one was skipped."""
        with _refusing:
            return Status(self._native.status())

    def exit_code(self, codes: ExitCodes = FAILURES) -> int:
        """The code a process exits with for it, by ``codes``: 0 where it
        holds or was skipped.

        :raises ValueError: for a code no process exits with.
        """
        with _refusing:
            return self._native.exit_code(codes.warn, codes.fail)

    def text(self) -> str:
        """Its lines for a person to read."""
        with _refusing:
            return self._native.text()

    def json(self) -> str:
        """Its JSON, in the format ``schemas/doctor-report.schema.json``
        describes."""
        with _refusing:
            return self._native.json()

    def github(self) -> str:
        """Its annotations on a GitHub Actions run, one for each check that
        did not simply hold."""
        with _refusing:
            return self._native.github()

    def markdown(self, within: int = STEP_SUMMARY) -> str:
        """The Markdown of a step's summary, within ``within`` bytes."""
        with _refusing:
            return self._native.markdown(within)

    def sarif(self, *, unplaced: str | None = None, root: str | None = None) -> str:
        """Its SARIF 2.1.0 log, with a finding that points at no file put at
        the file ``unplaced``, and every file written from the directory
        ``root``, where each is given."""
        with _refusing:
            return self._native.sarif(unplaced, root)

    def code_quality(self, *, unplaced: str | None = None) -> str:
        """GitLab's Code Quality report of it, with a finding that points at
        no file put at the file ``unplaced``, where it is given."""
        with _refusing:
            return self._native.code_quality(unplaced)

    def annotations(self, *, unplaced: str | None = None) -> str:
        """The annotations of a check run, JSON for a program that sends them
        to a forge: ``placed``, each check that is one, with its ``path``,
        ``line``, ``column``, ``level``, ``title`` and ``message``, and
        ``unplaced``, the id of each that points at no file, which is put at
        the file ``unplaced`` where it is given."""
        with _refusing:
            return self._native.annotations(unplaced)
