"""Every vector of ``vectors/schedule/`` a ``datetime`` holds, answered through this package as
the bridge's own runner answers it, each zone by its name in the database
the engine carries."""

from __future__ import annotations

from datetime import datetime
from typing import Any

import pytest

from lunarlight.schedule import Gap, ScheduleError, Stretch, Zone, cron, interval
from lunarlight_testing import answer_every, files, vector

BEFORE_THE_YEAR_1 = ("fires/utc/the-first-whole-minute-jiff-holds", "fires/utc/the-minute-the-first-instant-is-within")
"""The vectors passed over, whose instants are in the year -9999: a
``datetime`` holds none before the year 1."""


def instant(written: str) -> datetime:
    return datetime.fromisoformat(written)


def text(moment: datetime | None) -> str | None:
    """``moment`` as a vector writes an instant, in UTC."""
    return None if moment is None else moment.isoformat().replace("+00:00", "Z")


def shown(stretches: list[Stretch]) -> list[dict[str, Any]]:
    return [{"holds": one.holds, "start": text(one.start), "end": text(one.end)} for one in stretches]


def refused(error: ScheduleError) -> dict[str, Any]:
    """A refusal as a vector writes it: its kind, and the field it is about
    where it is about one."""
    told: dict[str, Any] = {"error": error.kind}
    if error.field is not None:
        told["field"] = error.field
    return told


def answer(case: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, in the shape of its
    ``expect``."""
    kind = case.split("/")[0]
    try:
        if kind == "cron":
            return {"ok": cron(given["text"])._asdict()}
        if kind == "interval":
            fires = interval(given["minutes"], instant(given["after"]), given["count"])
            return {"ok": [text(one) for one in fires]}
        zone = Zone.named(given["zone"])
        if kind == "fires":
            fires = zone.fires(given["cron"], instant(given["after"]), given["count"])
            return {"ok": [text(one) for one in fires]}
        if kind == "quiet":
            return {"ok": shown(zone.quiet(given["window"], map(instant, given["at"])))}
        if kind == "weekly":
            weekly = zone.weekly(given["window"], map(instant, given["at"]))
            return {"ok": {"written": weekly.written, "stretches": shown(weekly.stretches)}}
        assert kind == "instant", f"{case}: no such kind of case"
        return {"ok": text(zone.instant(given["wall"], Gap(given["gap"])))}
    except ScheduleError as error:
        return refused(error)


def test_every_vector_is_answered_as_it_expects() -> None:
    every = dict(files("schedule"))
    cases = [name.removesuffix(".json") for name in every if name.endswith(".json")]
    for case in BEFORE_THE_YEAR_1:
        # It is a vector, and its instant is one no datetime holds: a name
        # that is neither is not to be passed over.
        assert case in cases, f"{case} is no vector"
        cases.remove(case)
        given, _ = vector(every[f"{case}.json"].decode(), "schedule", case)
        with pytest.raises(ValueError, match="Invalid isoformat string"):
            instant(given["after"])

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(every[f"{case}.json"].decode(), "schedule", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 0
