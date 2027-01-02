"""What the classes of a problem hold to: none is changed, one that was refused
says that it is not made, and a text is named."""

from __future__ import annotations

import pytest

from lunarlight import problem
from lunarlight.problem import Backoff, Came, Declared, Problem, Remedy, Retry, Step
from lunarlight_testing import by_name, unchanging, unmade

DECLARED = Declared("ACME_E0001", 409, "It has shipped", "Return it.")


@pytest.mark.parametrize(
    "held",
    [
        DECLARED,
        Remedy("Call the carrier."),
        Step("label", Came.DONE),
        Problem(declared=DECLARED, what="It shipped.", means="It stays.", todo="Return it."),
        Backoff(),
        Retry(),
    ],
    ids=lambda held: type(held).__name__,
)
def test_a_value_is_not_changed(held: object) -> None:
    assert unchanging(held)


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(problem) == {
        "Declared": "Declared(not made)",
        "Problem": "Problem(not made)",
        "Remedy": "Remedy(not made)",
        "Step": "Step(not made)",
    }


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Backoff) == {"first", "jitter", "longest"}
    assert by_name(Problem) == {
        "cause",
        "declared",
        "detail",
        "marking_detail",
        "means",
        "members",
        "remedies",
        "retry_after",
        "state",
        "steps",
        "todo",
        "todo_at",
        "what",
    }
