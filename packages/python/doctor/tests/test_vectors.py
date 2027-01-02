"""Every vector of ``vectors/doctor/``, answered through this package as the
crate's own runner answers it: the report a vector writes, each secret of
its evidence a ``Secret``, rendered the seven ways it expects."""

from __future__ import annotations

from typing import Any

from lunarlight.doctor import STEP_SUMMARY, Check, Evidence, Location, Report, Status
from lunarlight.secret import Secret, SecretText
from lunarlight_testing import answer_every, shared, vector


def value(given: Any) -> str | SecretText | None:
    """The value of a piece of evidence a vector writes: a text, or its
    pieces, where a secret is ``{"secret": value, "name": name}``."""
    if given is None or isinstance(given, str):
        return given
    return SecretText(piece["plain"] if "plain" in piece else Secret(piece["secret"], piece["name"]) for piece in given)


def check(given: dict[str, Any]) -> Check:
    """The check a vector writes."""
    place = given.get("location")
    return Check(
        given["id"],
        given["title"],
        Status(given["status"]),
        given["what"],
        given.get("means"),
        given.get("todo"),
        None if place is None else Location(place["file"], place.get("line"), place.get("column")),
        [Evidence(seen["name"], value(seen["value"])) for seen in given.get("evidence", [])],
        given.get("said"),
    )


def answer(given: dict[str, Any]) -> dict[str, str]:
    """The seven renderings of the report ``given`` describes."""
    report = Report(given["name"], [check(one) for one in given["checks"]], extension=given.get("extension"))
    unplaced = given.get("unplaced")
    return {
        "annotations": report.annotations(unplaced=unplaced),
        "code_quality": report.code_quality(unplaced=unplaced),
        "github": report.github(),
        "json": report.json(),
        "markdown": report.markdown(given.get("within", STEP_SUMMARY)),
        "sarif": report.sarif(unplaced=unplaced, root=given.get("root")),
        "text": report.text(),
    }


def test_every_vector_is_answered_as_it_expects() -> None:
    texts = dict(shared("doctor"))

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(texts[case], "doctor", case)
        return expected, {"ok": answer(given)}

    assert answer_every(((case, case) for case in texts), one) == 25
