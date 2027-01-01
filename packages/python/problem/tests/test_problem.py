"""What a problem says beside the vectors: that its defaults are the
crate's, what its document leaves out, and what is refused."""

from __future__ import annotations

import json
from dataclasses import replace
from datetime import timedelta

import pytest

from lunarlight.problem import (
    Backoff,
    Came,
    Declared,
    Documented,
    MemberError,
    Problem,
    Remedy,
    Retry,
    Said,
    State,
    Step,
    _Answer,
    _Written,
    document,
    explained,
    folded,
)
from lunarlight_native import Failure, _native
from lunarlight_testing import raising, tables

SHIPPED = Declared(
    "ACME_E0001", 409, "The order has already shipped", "Return it instead.", "https://acme.example/errors"
)
PROBLEM = Problem(declared=SHIPPED, what="Order 7 shipped.", means="It can no longer change.", todo="Return it.")
VALUE = "hunter2-not-a-real-password"


HELD = Problem(
    declared=SHIPPED,
    what=VALUE,
    means=VALUE,
    todo=VALUE,
    detail=f"the carrier answered {VALUE}",
    cause=replace(PROBLEM, what=VALUE, detail=VALUE),
    todo_at=f"https://acme.example/?token={VALUE}",
    remedies=[Remedy(VALUE, VALUE), Remedy(VALUE)],
    steps=[Step(VALUE, Came.FAILED, VALUE)],
    members=[("trace_id", f'"{VALUE}"')],
)
"""A problem that holds a credential in each text it was given."""


def test_nothing_prints_what_a_problem_was_given() -> None:
    for held, shown in [
        (HELD, "Problem(ACME_E0001, detail, members=[trace_id])"),
        (PROBLEM, "Problem(ACME_E0001)"),
        (replace(PROBLEM, members=[(f"{VALUE}!", "1"), ("b", "2")]), "Problem(ACME_E0001, members=[?, b])"),
        (replace(SHIPPED, title=VALUE, docs=VALUE, index=VALUE, means=VALUE), "Declared(ACME_E0001)"),
        (HELD.remedies[0], "Remedy(place)"),
        (HELD.remedies[1], "Remedy()"),
        (HELD.steps[0], "Step(failed)"),
        (Documented(VALUE, 1), f"Documented({len(VALUE)} characters, exit=1)"),
        (Said("ACME_E0001", VALUE, 2, VALUE), "Said(ACME_E0001, times=2)"),
    ]:
        for way in (repr(held), str(held), f"{held}", f"{held!r}"):
            assert way == shown
        assert repr([held]) == f"[{shown}]"
    assert repr(replace(PROBLEM, cause=HELD)) == repr(PROBLEM)


def test_no_error_shows_what_a_problem_was_given() -> None:
    def failed() -> None:
        raise RuntimeError(f"the job failed: {HELD}")

    refused = replace(HELD, members=[*HELD.members, ("status", f'"{VALUE}"')])
    unexplained = replace(HELD, declared=replace(SHIPPED, docs=" "))
    for call in (
        failed,
        lambda: document(refused),
        lambda: folded([HELD, refused]),
        lambda: document(unexplained),
        lambda: document(replace(HELD, cause=unexplained)),
    ):
        shown = raising(call)
        assert "Problem(ACME_E0001" in shown
        assert VALUE not in shown


def test_the_document_holds_the_member_that_is_not_printed() -> None:
    written = document(HELD)
    assert json.loads(written.document)["trace_id"] == VALUE
    assert VALUE not in repr(written)


def test_the_defaults_are_the_crate_s() -> None:
    crate, retry = tables("problem"), Retry()
    assert crate["FAILURE"] == SHIPPED.exit == document(PROBLEM).exit
    millis = timedelta(milliseconds=1)
    assert crate["RETRY"] == {
        "attempts": retry.attempts,
        "first_ms": retry.backoff.first // millis,
        "longest_ms": retry.backoff.longest // millis,
        "jitter": retry.backoff.jitter,
    }


def test_a_document_says_that_there_is_a_detail_and_never_what_it_says() -> None:
    detailed = replace(PROBLEM, detail=f"the carrier answered {VALUE}")
    assert document(detailed) == document(PROBLEM)
    marked = document(replace(detailed, marking_detail=True)).document
    assert VALUE not in marked
    assert json.loads(marked)["detail_withheld"] is True


def test_a_document_says_where_a_problem_stands_and_what_else_there_is_to_do() -> None:
    told = replace(
        PROBLEM,
        state=State.GUIDED,
        todo_at="/orders/7",
        remedies=[Remedy("Call the carrier."), Remedy("Open the order.", "/orders/7")],
        steps=[
            Step("charge", Came.DONE, lasting=True),
            Step("label", Came.FAILED, "unreachable"),
            Step("mail", Came.NOT_REACHED),
        ],
    )
    written = json.loads(document(told).document)
    assert "state" not in json.loads(document(PROBLEM).document)
    assert written["state"] == "guided"
    assert written["remedies"] == [
        {"action": "Return it.", "place": "/orders/7"},
        {"action": "Call the carrier."},
        {"action": "Open the order.", "place": "/orders/7"},
    ]
    assert [step["came"] for step in written["steps"]] == ["done", "failed", "not_reached"]
    assert [step.get("lasting", False) for step in written["steps"]] == [True, False, False]


def test_a_member_whose_text_looks_like_the_end_of_the_answer_is_written_as_it_is() -> None:
    member = '{"document":{},"exit":9}'
    written = document(replace(PROBLEM, members=[("nested", member)]))
    assert written.document.endswith(f',"nested":{member}}}')
    assert written.exit == 1
    with pytest.raises(MemberError) as refused:
        document(replace(PROBLEM, members=[("status", "1")]))
    assert refused.value.kind == "reserved"
    with pytest.raises(MemberError) as unfolded:
        folded([PROBLEM, replace(PROBLEM, members=[("status", "1")])])
    assert unfolded.value.kind == "reserved"


def test_a_code_that_does_not_explain_itself_is_refused() -> None:
    blank = replace(SHIPPED, docs=" ")
    assert explained(SHIPPED)
    assert not explained(blank)
    assert not explained(replace(SHIPPED, exit=0))
    with pytest.raises(ValueError, match="does not explain itself"):
        document(replace(PROBLEM, declared=blank))
    with pytest.raises(ValueError, match="names the index"):
        document(replace(PROBLEM, declared=replace(SHIPPED, index=None)))


def test_a_name_that_is_no_utf_8_is_still_told() -> None:
    name = b"caf\xe9".decode("utf-8", "surrogateescape")
    assert json.loads(document(replace(PROBLEM, what=name)).document)["detail"] == "caf\ufffd"


def test_a_wait_that_is_past_is_none_and_a_count_is_whole() -> None:
    past = Backoff(first=timedelta(seconds=-1))
    assert Retry(3, past).after(1).wait == timedelta(0)
    retry = Retry(3)
    with pytest.raises(ValueError, match="cannot be read"):
        retry.after(-1)


def test_what_is_on_its_way_prints_without_what_it_holds() -> None:
    assert repr(_Written(held=VALUE)) == "{...}"
    assert repr(_Answer(VALUE)) == "'...'"


def test_a_question_the_engine_cannot_read_is_a_value_error(monkeypatch: pytest.MonkeyPatch) -> None:
    def refuses(_: str) -> bool:
        raise Failure('{"kind": "request", "message": "unread", "detail": {}}')

    monkeypatch.setattr(_native, "problem_explained", refuses)
    with pytest.raises(ValueError, match="unread"):
        explained(SHIPPED)
