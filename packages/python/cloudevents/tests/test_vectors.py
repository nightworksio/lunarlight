"""Every vector of ``vectors/cloudevents/``, answered through this package as
the crate's own runner answers it. A case's kind is its first two
directories."""

from __future__ import annotations

import base64
from typing import Any

from lunarlight.cloudevents import CloudEventError, Event, Json, Limits, Message, received
from lunarlight_testing import answer_every, body, shared, vector


def held(given: dict[str, Any], key: str) -> bytes:
    """The bytes the input holds under ``key``."""
    read = body(given, key)
    assert read is not None, f"no {key}"
    return read


def limits(given: dict[str, Any]) -> Limits:
    """The limits a vector sets, each the package's own where it sets
    none."""
    return Limits(**given.get("limits", {}))


def event(given: dict[str, Any]) -> Event:
    """The event a vector writes as its parts."""
    parts = dict(given)
    data = parts.pop("data", None)
    if data is not None:
        [(kind, text)] = data.items()
        if kind == "json":
            parts["data"] = Json(text)
        else:
            parts["data"] = base64.b64decode(text) if kind == "base64" else text
    return Event(parts.pop("id"), parts.pop("source"), parts.pop("type"), **parts)


def written(read: Event) -> dict[str, Any]:
    """``read`` as a vector writes it."""
    parts: dict[str, Any] = {
        "id": read.id,
        "source": read.source,
        "type": read.type,
        "datacontenttype": read.datacontenttype,
        "dataschema": read.dataschema,
        "subject": read.subject,
        "time": read.time,
        "extensions": read.extensions or None,
        "data": payload(read.data),
    }
    return {name: value for name, value in parts.items() if value is not None}


def payload(data: Json | str | bytes | None) -> dict[str, str] | None:
    """``data`` as a vector writes it."""
    if data is None:
        return None
    if isinstance(data, Json):
        return {"json": data.text}
    if isinstance(data, str):
        return {"text": data}
    return {"base64": base64.b64encode(data).decode()}


def sent(given: dict[str, Any]) -> dict[str, Any]:
    """The message that carries the events of ``given``, as a vector writes
    it."""
    events = [event(one) for one in given["events"]]
    if given["mode"] == "batched":
        message = Message.batched(events)
    else:
        [one] = events
        message = {"binary": Message.binary, "structured": Message.structured}[given["mode"]](one)
    headers = [[name, value] for name, value in message.headers]
    try:
        return {"headers": headers, "body": message.body.decode()}
    except UnicodeDecodeError:
        return {"headers": headers, "body_base64": base64.b64encode(message.body).decode()}


def answer(kind: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, a case of ``kind``."""
    if kind == "json/read":
        return written(Event.from_json(held(given, "document"), limits(given)))
    if kind == "json/batch":
        return [written(one) for one in Event.batch_from_json(held(given, "document"), limits(given))]
    if kind == "json/each":
        read = Event.each_of_batch(held(given, "document"), limits(given))
        return [told(one) if isinstance(one, CloudEventError) else {"ok": written(one)} for one in read]
    if kind == "json/write":
        return event(given["event"]).to_json().decode()
    if kind == "http/read":
        message = received([(name, value) for name, value in given["headers"]], held(given, "body"), limits(given))
        return {"mode": message.mode, "events": [written(one) for one in message.events]}
    assert kind == "http/write", f"no kind of case {kind}"
    return sent(given)


def told(refused: CloudEventError) -> dict[str, Any]:
    """``refused`` as a vector writes it."""
    said = {"error": refused.kind, "attribute": refused.attribute, "event": refused.event}
    return {name: value for name, value in said.items() if value is not None}


def test_every_vector_is_answered_as_it_expects() -> None:
    texts = dict(shared("cloudevents"))

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(texts[case], "cloudevents", case)
        try:
            return expected, {"ok": answer("/".join(case.split("/")[:2]), given)}
        except CloudEventError as refused:
            return expected, told(refused)

    assert answer_every(((case, case) for case in texts), one) == 190
