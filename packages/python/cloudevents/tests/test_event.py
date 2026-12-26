"""What the vectors do not ask: the crate's constants, what is printed, what
is refused before the engine reads it, and which headers it is handed."""

from __future__ import annotations

import dataclasses
import json
from typing import Any

import pytest

from lunarlight.cloudevents import (
    BATCH_JSON,
    EVENT_JSON,
    HEADER_PREFIX,
    SPEC_VERSION,
    CloudEventError,
    Event,
    Json,
    Limits,
    Message,
    received,
)
from lunarlight_native import _native
from lunarlight_testing import tables

CRATE = tables("cloudevents")
TRACEPARENT = "00-0af7651916cd43dd8448eb211c80319c-b9c7c989f97918e1-01"


def test_the_constants_and_the_limits_are_the_crate_s() -> None:
    assert CRATE["BATCH_JSON"] == BATCH_JSON
    assert CRATE["EVENT_JSON"] == EVENT_JSON
    assert CRATE["HEADER_PREFIX"] == HEADER_PREFIX
    assert CRATE["SPEC_VERSION"] == SPEC_VERSION
    assert dataclasses.asdict(Limits()) == {
        "bytes": CRATE["MOST_BYTES"],
        "depth": CRATE["MOST_DEPTH"],
        "extensions": CRATE["MOST_EXTENSIONS"],
        "events": CRATE["MOST_EVENTS"],
    }


def test_an_event_answers_what_it_is_made_of() -> None:
    event = Event("1", "/s", "t", extensions={"b": 1, "a": True, "c": "d"}, data=Json(" [1] "))
    assert (event.id, event.source, event.type) == ("1", "/s", "t")
    assert (event.datacontenttype, event.dataschema, event.subject, event.time) == (None, None, None, None)
    assert list(event.extensions.items()) == [("a", True), ("b", 1), ("c", "d")]
    event.extensions.clear()
    assert event.extensions
    assert isinstance(event.data, Json)
    assert event.data.text == "[1]"
    assert Event("1", "/s", "t").data is None
    assert Event("1", "/s", "t", data=b"\xff").data == b"\xff"
    assert Event("1", "/s", "t", datacontenttype="text/plain", data="").data == ""


def test_nothing_printed_shows_a_value() -> None:
    event = Event("1", "/hunter2", "t", subject="hunter2", extensions={"key": "hunter2"}, data=Json('"hunter2"'))
    message = Message.binary(event)
    assert repr(event) == "Event(id='1', type='t', attributes=[source, subject, key], data=json)"
    assert repr(Event("1", "/s", "t")) == "Event(id='1', type='t', attributes=[source], data=None)"
    assert repr(event.data) == "Json(9 characters)"
    assert repr(message).endswith("body=9 bytes)")
    for shown in (event, event.data, message, received(message.headers, message.body)):
        assert "hunter2" not in f"{shown!r} {shown!s}"


def test_a_refusal_names_the_attribute_and_the_event_and_no_value() -> None:
    with pytest.raises(CloudEventError) as refused:
        Event("1", "/s", "t", subject="hunter2\n")
    assert (refused.value.kind, refused.value.attribute, refused.value.event) == ("characters", "subject", None)
    assert "hunter2" not in str(refused.value)

    with pytest.raises(CloudEventError) as refused:
        Event.batch_from_json(b'[{"specversion":"1.0","id":"1","source":"/s","type":"t"},{}]')
    assert (refused.value.kind, refused.value.attribute, refused.value.event) == ("missing", "specversion", 1)
    assert str(refused.value) == "event 1: specversion: a required attribute is missing"


@pytest.mark.parametrize("value", [1.5, float("nan"), None, 1 << 31, 1 << 70, [1], b"a"])
def test_an_extension_of_no_type_is_refused(value: Any) -> None:
    with pytest.raises(CloudEventError) as refused:
        Event("1", "/s", "t", extensions={"a": value})
    assert (refused.value.kind, refused.value.attribute) == ("type", "a")


@pytest.mark.parametrize("name", ["id", "source", "type", "datacontenttype", "dataschema", "subject", "time"])
def test_an_attribute_with_half_a_character_is_refused_by_its_name(name: str) -> None:
    parts: dict[str, Any] = {"id": "1", "source": "/s", "type": "t", name: "a\ud800"}
    with pytest.raises(CloudEventError) as refused:
        Event(**parts)
    assert (refused.value.kind, refused.value.attribute) == ("characters", name)


@pytest.mark.parametrize(
    ("more", "kind", "attribute"),
    [
        ({"extensions": {"a": "\ud800"}}, "characters", "a"),
        ({"extensions": {"\ud800": "a"}}, "name", None),
        ({"data": Json('"\ud800"')}, "data", "data"),
        ({"data": "\ud800", "datacontenttype": "text/plain"}, "data", "data"),
    ],
)
def test_half_a_character_is_refused_wherever_it_is(more: dict[str, Any], kind: str, attribute: str | None) -> None:
    with pytest.raises(CloudEventError) as refused:
        Event("1", "/s", "t", **more)
    assert (refused.value.kind, refused.value.attribute) == (kind, attribute)


def test_a_header_with_half_a_character_is_refused_as_one_past_ascii() -> None:
    headers = [*Message.binary(Event("1", "/s", "t")).headers, ("ce-x", "a\ud800")]
    with pytest.raises(CloudEventError) as refused:
        received(headers, b"")
    assert (refused.value.kind, refused.value.attribute) == ("escape", "x")


def test_an_event_read_to_a_greater_depth_is_written_again() -> None:
    data = "[" * 200 + "]" * 200
    document = f'{{"specversion":"1.0","id":"1","source":"/s","type":"t","data":{data}}}'.encode()
    event = Event.from_json(document, Limits(depth=300))
    assert event.to_json() == document
    assert Message.binary(event).body == data.encode()


def test_a_limit_below_zero_is_a_value_error() -> None:
    limits = Limits(bytes=-1)
    with pytest.raises(ValueError, match=r"."):
        Event.from_json(b"{}", limits)


def test_a_batch_is_written_and_read_in_its_order() -> None:
    events = [Event("1", "/s", "t"), Event("2", "/s", "t")]
    batch = Event.batch_to_json(events)
    assert batch == Message.batched(iter(events)).body
    assert [event.id for event in Event.batch_from_json(batch)] == ["1", "2"]
    assert json.loads(events[0].to_json())["specversion"] == SPEC_VERSION


def test_the_trace_of_an_event_is_in_its_extensions() -> None:
    message = Message.binary(Event("1", "/s", "t", extensions={"traceparent": TRACEPARENT}))
    assert ("ce-traceparent", TRACEPARENT) in message.headers
    assert received(message.headers, message.body).events[0].extensions == {"traceparent": TRACEPARENT}


def test_the_engine_is_handed_the_headers_of_the_event_alone(monkeypatch: pytest.MonkeyPatch) -> None:
    handed: list[Any] = []
    read = _native.cloudevents_received

    def seen(headers: str, body: bytes, limits: str) -> str:
        handed.extend(json.loads(headers))
        return read(headers, body, limits)

    monkeypatch.setattr(_native, "cloudevents_received", seen)
    message = Message.structured(Event("1", "/s", "t"))
    others = [("Authorization", "Bearer x"), ("Cookie", "a=b"), ("CE-Unread", "1")]
    headers = [("Content-Type", EVENT_JSON), *others]
    assert received(headers, message.body).mode == "structured"
    assert handed == [["Content-Type", EVENT_JSON], ["CE-Unread", "1"]]
