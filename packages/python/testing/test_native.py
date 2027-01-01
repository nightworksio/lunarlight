"""What a caller of the extension itself meets and no package asks of it: what
is left out of a call is none, a task is answered once, and nothing it makes
shows a credential."""

from __future__ import annotations

import json
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.redact import Redactor
from lunarlight.secret import Secret
from lunarlight.trace import Endpoint, Logger, Meter, Tracer
from lunarlight_native import Failure, _native

VALUE = "hunter2-sk-live-0123456789"
EMPTY = '{"version":1,"exchanges":[]}'
REQUEST = json.dumps({"method": "GET", "url": "https://api.example/", "headers": [], "body": {"text": ""}})


def test_a_call_that_hands_no_secret_hands_none() -> None:
    cassette = _native.Cassette.read(EMPTY, "{}")
    assert json.loads(cassette.scrubbed("{}").exchanges())["exchanges"] == []
    with pytest.raises(Failure):
        _native.Replay(cassette, "{}").send(REQUEST)
    assert _native.Report('{"name":"a doctor","checks":[]}').status() == "skip"
    assert json.loads(_native.Redactor("{}").text("plain"))["text"] == "plain"
    learned = _native.Learned("{}", 4)
    learned.sent("[]")
    assert learned.many() > 0


def test_a_task_is_answered_once() -> None:
    now = datetime(2027, 1, 15, 8, tzinfo=UTC).timestamp() * 1000.0
    task = _native.Recorder('{"scrub":{}}', [], None, lambda: now).send(REQUEST)
    assert isinstance(task, _native.Task)
    answer = json.dumps({"ok": {"status": 200, "headers": [], "body": {"text": "a"}}})
    assert isinstance(task.answer(answer), str)
    with pytest.raises(Failure, match="the task was answered already"):
        task.answer(answer)


def test_nothing_of_trace_shows_the_credential_it_sends() -> None:
    endpoint = Endpoint.json(Secret(f"https://collector.example/v1/logs?token={VALUE}"))
    meter = Meter("notes", Redactor(), "delta")
    made: list[Any] = [
        endpoint,
        Tracer("notes", endpoint, Redactor()),
        Logger("notes", endpoint, Redactor()),
        meter,
        meter.counter("requests"),
        meter.histogram("sizes"),
    ]
    for one in made:
        shown = repr(one._native)
        assert shown
        assert VALUE not in shown
