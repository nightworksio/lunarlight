"""Every vector of ``vectors/trace/``, answered through this package as the
crate's own runner answers it, each text through a redactor of the rules
that ship."""

from __future__ import annotations

import json
from datetime import UTC, datetime, timedelta
from typing import Any

from lunarlight.redact import Redactor
from lunarlight.secret import Bound, Secret
from lunarlight.trace import (
    DEFAULT_BOUNDS,
    Endpoint,
    Export,
    Limits,
    Logger,
    Meter,
    MisdirectedError,
    Sent,
    SpanContext,
    Status,
    TraceparentError,
    Tracer,
    TraceState,
    TraceStateError,
    read_traceparent,
)
from lunarlight_testing import answer_every, shared, vector

COLLECTOR = "https://collector.example/v1/"
"""The collector every export of a vector is sent to."""

EPOCH = datetime(1970, 1, 1, tzinfo=UTC)


class Clock:
    """A clock that tells the time it is set to."""

    def __init__(self, at: datetime = EPOCH) -> None:
        self.at = at

    def __call__(self) -> datetime:
        return self.at


def instant(nanos: str) -> datetime:
    """The instant ``nanos``, its digits, are after the Unix epoch: every
    instant of the vectors is a whole millisecond."""
    return EPOCH + timedelta(milliseconds=int(nanos) // 1_000_000)


def endpoint(case: str) -> Endpoint:
    return Endpoint.protobuf(COLLECTOR) if "/protobuf/" in case else Endpoint.json(COLLECTOR)


def written(case: str, sent: Export | None) -> Any:
    if sent is None:
        return None
    return sent.body.hex() if "/protobuf/" in case else json.loads(sent.body)


def value(attribute: dict[str, Any]) -> Any:
    for kind in ("text", "int", "bool"):
        if kind in attribute:
            return attribute[kind]
        if f"{kind}s" in attribute:
            return attribute[f"{kind}s"]
    if "doubles" in attribute:
        return [float(double) for double in attribute["doubles"]]
    return float(attribute["double"])


def attributes(given: list[dict[str, Any]] | None) -> list[tuple[str, Any]]:
    return [(attribute["key"], value(attribute)) for attribute in given or []]


def context(told: dict[str, Any]) -> SpanContext:
    state = told.get("tracestate")
    read = read_traceparent(told["traceparent"])
    return SpanContext(
        read.trace_id, read.span_id, read.sampled, True, TraceState.read([] if state is None else [state])
    )


def shown(context: SpanContext) -> Any:
    return {
        "trace_id": context.trace_id,
        "parent_id": context.span_id,
        "sampled": context.sampled,
        "tracestate": [list(member) for member in context.state.members],
    }


def parented(parent: dict[str, Any] | None, begun: list[SpanContext]) -> SpanContext | None:
    """The context a span of a vector is begun in: none, one of the spans
    begun before it, by its place, or one received."""
    if parent is None:
        return None
    return begun[parent["span"]] if "span" in parent else context(parent)


def traces(case: str, asked: dict[str, Any]) -> Any:
    drawn: list[bytes] = []
    for span in asked["spans"]:
        root = bytes.fromhex(span["trace_id"]) if span.get("parent") is None else b""
        drawn.append(root + bytes.fromhex(span["span_id"]))
    clock = Clock()
    most = asked.get("bytes")
    tracer = Tracer(
        asked["service"],
        endpoint(case),
        Redactor(),
        resource=attributes(asked.get("resource")),
        limits=None if most is None else Limits(bytes=most),
        clock=clock,
        random=lambda _: drawn.pop(0),
    )
    begun: list[SpanContext] = []
    for span in asked["spans"]:
        above = parented(span.get("parent"), begun)
        clock.at = instant(span["start"])
        made = tracer.begin(span["name"], span["kind"], above)
        assert made is not None
        made.set_all(attributes(span.get("attributes")))
        status = span.get("status")
        if status == "ok":
            made.status(Status.OK)
        elif status is not None:
            made.status(Status.error(status["error"]))
        begun.append(made.context)
        clock.at = instant(span["end"])
        made.end()
    return written(case, tracer.take())


def metrics(case: str, asked: dict[str, Any]) -> Any:
    clock = Clock(instant(asked["start"]))
    series = asked.get("series")
    limits = None if series is None else Limits(series=series)
    meter = Meter(asked["service"], Redactor(), asked["temporality"], limits=limits, clock=clock)
    kinds = {}
    for instrument in asked["instruments"]:
        name, description, unit = instrument["name"], instrument.get("description", ""), instrument.get("unit", "")
        kinds[name] = instrument["kind"]
        if instrument["kind"] == "counter":
            meter.counter(name, description, unit)
        else:
            meter.histogram(name, description, unit, instrument.get("bounds", DEFAULT_BOUNDS))
    sending = endpoint(case)
    read = []
    for step in asked["steps"]:
        for recorded in step["record"]:
            name = recorded["instrument"]
            told = attributes(recorded.get("attributes"))
            if kinds[name] == "counter":
                meter.counter(name).add(int(recorded["value"]), told)
            else:
                meter.histogram(name).record(recorded["value"], told)
        clock.at = instant(step["time"])
        read.append(meter.prometheus() if "/prometheus/" in case else written(case, meter.take(sending)))
    return read


def logs(case: str, asked: dict[str, Any]) -> Any:
    clock = Clock()
    logger = Logger(asked["service"], endpoint(case), Redactor(), clock=clock)
    for record in asked["records"]:
        clock.at = instant(record["time"])
        told = record.get("context")
        logger.emit(
            record["severity"],
            record["body"],
            attributes(record.get("attributes")),
            None if told is None else context(told),
        )
    return written(case, logger.take())


def answers(asked: dict[str, Any]) -> Any:
    """How many of the records of an ``answers/`` case, taken in one export,
    the collector took of those it answered its ``body`` of, in JSON."""
    records = asked["records"]
    answer = Sent(200, [("content-type", "application/json")], asked["body"].encode())
    sending = Endpoint.json(COLLECTOR)
    signal = asked["signal"]
    if signal == "traces":
        tracer = Tracer("answered", sending, Redactor(), clock=Clock(), random=lambda size: b"\x01" * size)
        for _ in range(records):
            made = tracer.begin("sent", "internal")
            assert made is not None
            made.end()
        export = tracer.take()
        assert export is not None
        return tracer.settle(export, answer)
    if signal == "metrics":
        meter = Meter("answered", Redactor(), "cumulative", clock=Clock())
        counter = meter.counter("sent")
        for record in range(records):
            counter.add(1, [("record", record)])
        export = meter.take(sending)
        assert export is not None
        return meter.settle(export, answer)
    logger = Logger("answered", sending, Redactor(), clock=Clock())
    for _ in range(records):
        logger.emit("info", "sent")
    export = logger.take()
    assert export is not None
    return logger.settle(export, answer)


def held(value: str, bound: dict[str, Any] | None) -> Secret:
    """The secret ``value``, under the name and bound to the hosts ``bound``
    says, or under none and to nothing where it is ``None``."""
    if bound is None:
        return Secret(value)
    hosts = Bound(bound["hosts"])
    return Secret(value, bound["name"]).bound_to(hosts.over_plain() if bound["plain"] else hosts)


def collector(asked: dict[str, Any]) -> Any:
    """The host of a collector, or that a secret of it is bound elsewhere,
    which the refusal says in the engine's words and names the secret of."""
    url = held(asked["url"], asked["url_bound"])
    key = held("Bearer tok-4f9a", asked["key_bound"])
    try:
        made = Endpoint(asked["encoding"], url, asked["signal"], [("authorization", key)])
    except MisdirectedError as refused:
        said, why = str(refused), refused
    else:
        return {"ok": {"host": made.host}}
    assert said.startswith("a secret bound to hosts")
    assert "tok-4f9a" not in said
    assert str(why.misdirected) == said
    assert why.misdirected.secret in {one["name"] for one in (asked["url_bound"], asked["key_bound"]) if one}
    return {"error": why.kind}


def answer(case: str, asked: dict[str, Any]) -> Any:
    kind = case.split("/")[0]
    try:
        if kind == "traceparent":
            read = read_traceparent(asked["traceparent"])
            return {
                "ok": {
                    "trace_id": read.trace_id,
                    "parent_id": read.span_id,
                    "sampled": read.sampled,
                    "written": read.traceparent,
                }
            }
        if kind == "tracestate":
            state = TraceState.read(asked["tracestate"])
            return {"ok": {"members": [list(member) for member in state.members], "written": str(state)}}
    except (TraceparentError, TraceStateError) as refused:
        return {"error": refused.kind}
    if kind == "context":
        received = SpanContext.received((name, value) for name, value in asked["headers"])
        return {"ok": None if received is None else shown(received)}
    if kind == "traces":
        return {"ok": traces(case, asked)}
    if kind == "metrics":
        return {"ok": metrics(case, asked)}
    if kind == "logs":
        return {"ok": logs(case, asked)}
    if kind == "answers":
        return {"ok": answers(asked)}
    if kind == "endpoint":
        return collector(asked)
    raise AssertionError(f"{case} is no kind of case trace answers")


def test_every_vector_is_answered() -> None:
    def answered(case: tuple[str, str]) -> tuple[Any, Any]:
        name, text = case
        asked, expect = vector(text, "trace", name)
        return expect, answer(name, asked)

    assert answer_every(((name, (name, text)) for name, text in shared("trace")), answered) > 0
