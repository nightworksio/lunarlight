"""An answer of the engine that cannot be read is raised, and never tells a
text as clean."""

from __future__ import annotations

import json
import time
import uuid
from collections.abc import Callable
from typing import Any

import pytest

from lunarlight.redact import (
    Alike,
    Checked,
    Gate,
    Learned,
    Redactor,
    Report,
    Shape,
    Stream,
    _rules,
    _system_millis,
    spelled,
)
from lunarlight.secret import Secret
from lunarlight_native import Failure, Fault, _native


class _Answering:
    """An engine that answers what a test says."""

    def __init__(self, answer: Any) -> None:
        self._answer = json.dumps(answer)

    def scan(self, _text: str) -> str:
        return self._answer

    def texts(self, _texts: str) -> str:
        return self._answer


def _redactor(answer: Any) -> Redactor:
    redactor = Redactor()
    object.__setattr__(redactor, "_native", _Answering(answer))
    return redactor


@pytest.mark.parametrize("answer", [None, {}, "", 0])
def test_no_answer_but_a_list_tells_a_text_as_clean(answer: Any) -> None:
    redactor = _redactor(answer)
    with pytest.raises(Fault):
        redactor.scan("a")
    assert _redactor([]).scan("a") == []


@pytest.mark.parametrize("answer", [None, {}, [], [{"text": "a", "report": {}}] * 2])
def test_as_many_texts_come_back_as_went_in(answer: Any) -> None:
    redactor = _redactor(answer)
    with pytest.raises(Fault):
        redactor.texts(["a"])


def test_each_text_is_counted_into_the_report_and_however_many_there_are() -> None:
    report = Report({"known:TOKEN": 1})
    answers = [{"text": str(at), "report": {"known:TOKEN": 1}} for at in range(1000)]
    assert _redactor(answers).texts(["a"] * 1000, report) == [str(at) for at in range(1000)]
    assert report == {"known:TOKEN": 1001}


def _failing(*_: object) -> str:
    raise Failure('{"kind": "request", "message": "refused", "detail": {}}')


def test_what_the_engine_refuses_is_the_package_s_error(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_native, "redact_standard", _failing)
    with pytest.raises(ValueError, match="refused"):
        Shape.standard()


@pytest.mark.parametrize("shortest", [0, -1, True, "4"])
def test_a_shortest_known_value_is_of_a_character_or_more(shortest: Any) -> None:
    with pytest.raises(ValueError, match="1 character or more"):
        Redactor(shortest_known=shortest)


def test_a_known_value_of_one_character_is_looked_for_where_it_is_asked() -> None:
    assert json.loads(_rules("*", None, None, (), False, shortest_known=1)[0])["shortest_known"] == 1


def test_a_stream_is_made_by_a_redactor_alone() -> None:
    with pytest.raises(TypeError, match=r"Redactor\.stream"):
        Stream()


class _Any:
    """What says it is whatever it is asked beside."""

    __hash__ = None  # type: ignore[assignment]

    def __eq__(self, _other: object) -> bool:
        return True

    def __ne__(self, _other: object) -> bool:
        return False


def test_a_checked_text_is_made_by_a_gate_alone() -> None:
    with pytest.raises(TypeError, match="made by a Gate"):
        Checked(None, "a")
    checked = Gate([Secret("hunter2")]).check("plain")
    assert (checked.text, str(checked)) == ("plain", "plain")


def test_a_checked_text_is_made_by_nothing_that_says_it_is_a_gate() -> None:
    posing = _Any()
    with pytest.raises(TypeError, match="made by a Gate"):
        Checked(posing, "a")


def test_what_is_no_text_is_refused_by_what_reads_it() -> None:
    no_text = Secret(b"\xff")
    with pytest.raises(ValueError, match=r"."):
        Gate([no_text])
    with pytest.raises(ValueError, match="there is no spelling nothing"):
        spelled("sesame", "nothing")


def test_two_values_differ_where_they_say() -> None:
    alike = Alike()
    assert alike.difference({"a": 1}, {"a": 1}) is None
    assert alike.difference({"a": 1}, {"a": 2}) == ["/a"]
    with pytest.raises(ValueError, match=r"."):
        alike.difference_json("{", "{}")


@pytest.mark.parametrize(("digits", "pointers"), [(31, [""]), (32, None), (33, [""])])
def test_a_text_of_32_hexadecimal_digits_is_made_afresh_unless_it_is_said(
    digits: int, pointers: list[str] | None
) -> None:
    assert Alike().difference("a" * digits, "b" * digits) == pointers


def test_a_uuid_and_a_moment_are_made_afresh_unless_it_is_said() -> None:
    made = {"uuids": (str(uuid.UUID(int=1)), str(uuid.UUID(int=2)))}
    made["moments"] = ("2026-12-14T13:00:00Z", "2026-12-14T13:00:01Z")
    for kind, (held, taken) in made.items():
        assert Alike().difference(held, taken) is None
        assert Alike(**{kind: False}).difference(held, taken) == [""]  # type: ignore[arg-type]


def test_the_system_s_clock_is_read_in_milliseconds(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(time, "time_ns", lambda: 1_700_000_000_250_999_999)
    assert _system_millis() == 1_700_000_000_250


def test_a_learner_hands_out_a_gate_of_what_it_holds() -> None:
    learned = Learned(4)
    learned.keep(Secret("hunter2"))
    assert learned.gate().finds("a hunter2 b")
    with pytest.raises(TypeError, match="is a Secret"):
        learned.keep("hunter2")  # type: ignore[arg-type]


def test_what_a_learner_cannot_hold_is_refused() -> None:
    with pytest.raises(ValueError, match=r"."):
        Learned(4, marker_key=Secret("short"))


@pytest.mark.parametrize(
    "call",
    [
        lambda: Learned(4).crowded_past(-1),
        lambda: Learned(-1),
        lambda: Learned(2**32),
        lambda: Redactor().stream(longest_line=-1),
        lambda: Alike(hex=(-1,)),
    ],
)
def test_a_number_the_engine_does_not_count_is_refused(call: Callable[[], object]) -> None:
    with pytest.raises(ValueError, match="a number is negative or larger than the engine counts"):
        call()
