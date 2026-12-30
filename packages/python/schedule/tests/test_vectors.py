"""Every vector of ``vectors/schedule/``, answered through this package as
the bridge's own runner answers it, each zone by its name in the database
the engine carries."""

from __future__ import annotations

from typing import Any

from lunarlight.schedule import Gap, ScheduleError, Zone, cron, interval
from lunarlight_testing import answer_every, files, vector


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
            return {"ok": interval(given["minutes"], given["after"], given["count"])}
        zone = Zone.named(given["zone"])
        if kind == "fires":
            return {"ok": zone.fires(given["cron"], given["after"], given["count"])}
        if kind == "quiet":
            return {"ok": [stretch._asdict() for stretch in zone.quiet(given["window"], given["at"])]}
        if kind == "weekly":
            weekly = zone.weekly(given["window"], given["at"])
            return {"ok": {"written": weekly.written, "stretches": [one._asdict() for one in weekly.stretches]}}
        assert kind == "instant", f"{case}: no such kind of case"
        return {"ok": zone.instant(given["wall"], Gap(given["gap"]))}
    except ScheduleError as error:
        return refused(error)


def test_every_vector_is_answered_as_it_expects() -> None:
    every = dict(files("schedule"))
    cases = [name.removesuffix(".json") for name in every if name.endswith(".json")]

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(every[f"{case}.json"].decode(), "schedule", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 0
