"""What the classes of a redactor hold to: one that was refused says that it is
not made, and a setting is named."""

from __future__ import annotations

from lunarlight import redact
from lunarlight.redact import Alike, Learned, Redactor, RuleError
from lunarlight_testing import by_name, unmade


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(redact) == {"Checked": "Checked(not made)", "Shape": "Shape(not made)"}


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Alike) == {"hex", "moments", "uuids"}
    assert by_name(Learned) == {
        "keys",
        "known",
        "marker",
        "marker_key",
        "named_known",
        "replaced",
        "shapes",
        "shortest_known",
    }
    assert by_name(Redactor) == {
        "handed",
        "keys",
        "known",
        "marker",
        "marker_key",
        "named_known",
        "references",
        "replaced",
        "shapes",
        "shortest_known",
    }
    assert by_name(RuleError) == {"marker", "name", "reason"}
