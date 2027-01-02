"""When a cron expression or an interval fires, and whether a quiet window
holds, with the engine of the Rust crate ``lunarlight-schedule``, reached
through ``lunarlight-native``.

A :class:`Zone` is a time zone, made once and kept: by its name, from the
time zone database the engine carries, so every machine reads the same
rules, or from the bytes of its file. Every question of a wall clock is
asked of one.

An instant is a ``datetime`` with its offset from UTC, of which a part of a
millisecond is cut toward the past, and is answered in UTC; one without an
offset is refused. A time on a wall clock is ``YYYY-MM-DDTHH:MM:SS``. An expression or a window that is none raises
:class:`ScheduleError`, whose ``kind`` every language shares and whose
``field`` names the field of an expression it is about.
"""

from __future__ import annotations

import json
from collections.abc import Iterable
from datetime import datetime
from enum import StrEnum
from typing import Any, Final, NamedTuple, final

import lunarlight_native
from lunarlight_native import Failed, Refusal, Refusing, _native, instant_read, instant_written, shown

__all__ = [
    "VERSION",
    "Cron",
    "Gap",
    "ScheduleError",
    "Stretch",
    "Weekly",
    "Zone",
    "cron",
    "interval",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("schedule", VERSION)


class ScheduleError(Refusal, ValueError):
    """An expression, a window or an interval that is none, by the crate's
    ``kind``, such as ``out_of_bounds`` or ``window``, and the ``field`` of
    the expression it is about, where it is about one. The message quotes
    nothing of the text."""

    def __init__(self, kind: str, field: str | None, message: str) -> None:
        super().__init__(kind, message)
        self.field = field


def _refusal(said: Failed) -> ScheduleError:
    return ScheduleError(said.kind, said.detail.get("field"), said.message)


_refusing: Final = Refusing({}, default=_refusal)


class Cron(NamedTuple):
    """A cron expression read: the values of each field from the least,
    Sunday as 0, and whether a day either of its two day fields names is
    enough."""

    minute: list[int]
    hour: list[int]
    day: list[int]
    month: list[int]
    weekday: list[int]
    either_day: bool


class Stretch(NamedTuple):
    """The stretch of a window an instant is in or comes before: whether the
    instant is in it, the first instant in it and the first after it, the
    two ``None`` where there is no stretch to come."""

    holds: bool
    start: datetime | None
    end: datetime | None


class Weekly(NamedTuple):
    """A window of chosen days as every language writes it, and the stretch
    each instant asked about is in or comes before."""

    written: str
    stretches: list[Stretch]


class Gap(StrEnum):
    """What a time on a wall clock stands for where the clocks skip it."""

    JUMP = "jump"
    """The instant the clocks jump over it, as a schedule reads it."""

    SHIFT = "shift"
    """As far past the jump as it is past the start of the gap, as a
    calendar's events are placed."""


def _asked(call: Any, request: dict[str, Any]) -> Any:
    """What ``call`` answers ``request``, read from JSON."""
    with _refusing:
        return json.loads(call(json.dumps(request)))


def _instants(read: list[dict[str, int]]) -> list[datetime]:
    return [instant_read(one) for one in read]


def _end(read: dict[str, int] | None) -> datetime | None:
    """One end of a stretch, ``None`` where there is none to come."""
    return None if read is None else instant_read(read)


def _stretches(read: list[dict[str, Any]]) -> list[Stretch]:
    return [Stretch(one["holds"], _end(one["start"]), _end(one["end"])) for one in read]


@final
class Zone:
    """A time zone, as the engine reads a wall clock in it."""

    __slots__ = ("_name", "_zone")

    def __init__(self, zone: _native.Zone, name: str | None) -> None:
        self._zone = zone
        self._name = name

    @classmethod
    def named(cls, name: str) -> Zone:
        """The zone the time zone database names ``name``, such as
        ``Europe/Amsterdam``, in any case.

        :raises ValueError: where it names none.
        """
        with _refusing:
            return cls(_native.Zone.named(name), name)

    @classmethod
    def tzif(cls, data: bytes) -> Zone:
        """The zone whose file in the time zone database, in the format of
        RFC 9636, is ``data``.

        :raises ValueError: where it is no such file.
        """
        with _refusing:
            return cls(_native.Zone.tzif(data), None)

    @shown
    def __repr__(self) -> str:
        """The zone by its name, or as read from its file."""
        return "Zone(tzif)" if self._name is None else f"Zone({self._name!r})"

    def fires(self, expression: str, after: datetime, count: int) -> list[datetime]:
        """The first ``count`` instants ``expression`` fires at after
        ``after``, at most 1000, or fewer where there are no more before the
        end of the year 9999.

        :raises ScheduleError: for an expression that is none.
        """
        firing = {"cron": expression, "after": instant_written(after), "count": count}
        return _instants(_asked(self._zone.fires, firing))

    def quiet(self, window: str, at: Iterable[datetime]) -> list[Stretch]:
        """The stretch of ``window``, of every day, such as ``22:00-07:00``,
        each instant of ``at`` is in or comes before.

        :raises ScheduleError: for a window that is none.
        """
        return _stretches(_asked(self._zone.quiet, {"window": window, "at": [instant_written(one) for one in at]}))

    def weekly(self, window: str, at: Iterable[datetime]) -> Weekly:
        """The same of a window of chosen days of the week, written as
        ``Mon-Fri 22:00-07:00; Sat-Sun``.

        :raises ScheduleError: for a window that is none.
        """
        read = _asked(self._zone.weekly, {"window": window, "at": [instant_written(one) for one in at]})
        return Weekly(read["written"], _stretches(read["stretches"]))

    def instant(self, wall: str, gap: Gap = Gap.JUMP) -> datetime | None:
        """The instant the time ``wall`` on the zone's wall clock stands
        for, or ``None`` past the last instant there is.

        :raises ValueError: where ``wall`` is no such time.
        """
        with _refusing:
            placed = self._zone.instant(json.dumps({"wall": wall, "gap": str(gap)}))
        return None if placed is None else instant_read(json.loads(placed))


def cron(text: str) -> Cron:
    """The cron expression ``text``, read.

    :raises ScheduleError: for a text that is no expression.
    """
    with _refusing:
        read = json.loads(_native.schedule_cron(text))
    return Cron(read["minute"], read["hour"], read["day"], read["month"], read["weekday"], read["either_day"])


def interval(minutes: int, after: datetime, count: int) -> list[datetime]:
    """The first ``count`` instants an interval of ``minutes`` fires at after
    ``after``, which no zone has a say in.

    :raises ScheduleError: of kind ``interval`` for one of no minute or of
        more than a year of them.
    """
    firing = {"minutes": minutes, "after": instant_written(after), "count": count}
    return _instants(_asked(_native.schedule_interval, firing))
