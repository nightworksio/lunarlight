"""What the classes of a report hold to: none that is a value is changed, and a
setting is named."""

from __future__ import annotations

import pytest

from lunarlight.doctor import Check, Evidence, Location, Report, Status
from lunarlight_testing import by_name, unchanging


@pytest.mark.parametrize(
    "held",
    [
        Location("notes.toml"),
        Evidence("seen"),
        Check("token", "A token", Status.OK, "It holds."),
    ],
    ids=lambda held: type(held).__name__,
)
def test_a_value_is_not_changed(held: object) -> None:
    assert unchanging(held)


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Report) == {"extension"}
    assert by_name(Report.sarif) == {"root", "unplaced"}
    assert by_name(Report.code_quality) == {"unplaced"}
    assert by_name(Report.annotations) == {"unplaced"}
