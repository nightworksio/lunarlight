"""An answer of the engine that cannot be read is raised, and never tells a
text as clean."""

from __future__ import annotations

import json
from typing import Any

import pytest

from lunarlight.redact import Redactor
from lunarlight_native import Fault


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
