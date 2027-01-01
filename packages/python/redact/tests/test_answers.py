"""An answer of the engine that cannot be read is raised, and never tells a
text as clean."""

from __future__ import annotations

import json
from collections.abc import Callable
from typing import Any

import pytest

from lunarlight.redact import Alike, Checked, Gate, Learned, Redactor, Shape, Stream, spelled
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


def test_a_stream_is_made_by_a_redactor_alone() -> None:
    with pytest.raises(TypeError, match=r"Redactor\.stream"):
        Stream()


def test_a_checked_text_is_made_by_a_gate_alone() -> None:
    with pytest.raises(TypeError, match="made by a Gate"):
        Checked(None, "a")
    checked = Gate([Secret("hunter2")]).check("plain")
    assert (checked.text, str(checked)) == ("plain", "plain")


def test_what_is_no_text_is_refused_by_what_reads_it() -> None:
    with pytest.raises(ValueError, match=r"."):
        Gate([Secret(b"\xff")])
    with pytest.raises(ValueError, match="there is no spelling nothing"):
        spelled("sesame", "nothing")


def test_two_values_differ_where_they_say() -> None:
    alike = Alike()
    assert alike.difference({"a": 1}, {"a": 1}) is None
    assert alike.difference({"a": 1}, {"a": 2}) == ["/a"]
    with pytest.raises(ValueError, match=r"."):
        alike.difference_json("{", "{}")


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
