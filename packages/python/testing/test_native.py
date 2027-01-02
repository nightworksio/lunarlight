"""What a caller of the extension itself meets and no package asks of it: what
is left out of a call is none, a task is answered once, and nothing it makes
shows a credential."""

from __future__ import annotations

import json
from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.redact import Redactor
from lunarlight.secret import Secret
from lunarlight.trace import Endpoint, Logger, Meter, Tracer
from lunarlight_native import Failure, _native, asked_at

VALUE = "hunter2-sk-live-0123456789"
EMPTY = '{"version":1,"exchanges":[]}'
REQUEST = json.dumps({"method": "GET", "url": "https://api.example/", "headers": [], "body": {"text": ""}})


def test_a_call_that_hands_no_secret_hands_none() -> None:
    cassette = _native.Cassette.read(EMPTY, "{}")
    assert json.loads(cassette.scrubbed("{}").exchanges())["exchanges"] == []
    replay = _native.Replay(cassette, "{}")
    with pytest.raises(Failure):
        replay.send(REQUEST)
    assert _native.Report('{"name":"a doctor","checks":[]}').status() == "skip"
    assert json.loads(_native.Redactor("{}").text("plain"))["text"] == "plain"
    learned = _native.Learned("{}", 4)
    learned.sent("[]")
    assert learned.many() > 0


def test_a_task_is_answered_once() -> None:
    now = asked_at(datetime(2027, 1, 15, 8, tzinfo=UTC))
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
    held = [one._native for one in made]
    span = held[1].begin('{"name":"work","kind":"internal","parent":null}', bytes(range(1, 25)), 0)
    assert span is not None
    held.append(span)
    span.end(1)
    export = held[1].take()
    assert export is not None
    held.append(export)
    names = ("Endpoint", "Tracer", "Logger", "Meter", "Counter", "Histogram", "Span", "Export")
    for one, name in zip(held, names, strict=True):
        shown = repr(one)
        assert shown.startswith(name)
        assert VALUE not in shown


def test_a_tracer_that_holds_nothing_has_nothing_due() -> None:
    assert not Tracer("notes", Endpoint.json("https://collector.example/v1/traces"), Redactor()).due()


@pytest.mark.parametrize(
    ("check", "wrong"),
    [
        (_native.redact_check_shape, '{"name":"a key","pattern":"("}'),
        (_native.statement_check_options, '{"year":2026,"format":"camt"}'),
    ],
    ids=["a shape", "options"],
)
def test_what_is_checked_as_it_is_made_is_refused_there(check: Callable[[str], None], wrong: str) -> None:
    # What reads it later refuses it in the same words, and would hide a check
    # that lets everything through.
    with pytest.raises(Failure):
        check(wrong)
