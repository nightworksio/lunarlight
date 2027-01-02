"""A tracer, a meter and a logger keep what they are told through the
redactor, and send it through the caller's client."""

from __future__ import annotations

import json
import math
from collections.abc import Callable
from datetime import UTC, datetime, timedelta
from typing import Any

import pytest

from lunarlight.redact import Redactor
from lunarlight.trace import (
    Endpoint,
    Export,
    ExportError,
    Limits,
    Logger,
    Meter,
    Scope,
    Sent,
    SpanContext,
    Status,
    TraceparentError,
    Tracer,
    TraceState,
    TraceStateError,
    Unanswered,
    Value,
    read_traceparent,
)

COLLECTOR = "https://collector.example/v1/traces"
PARENT = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"


AT = datetime(2027, 1, 15, 8, tzinfo=UTC)


class Clock:
    def __init__(self) -> None:
        self.at = AT

    def __call__(self) -> datetime:
        return self.at


def test_a_header_is_read_or_refused_by_its_kind() -> None:
    read = read_traceparent(f" {PARENT} ")
    assert (read.trace_id, read.span_id, read.sampled, read.remote) == (
        "0af7651916cd43dd8448eb211c80319c",
        "b7ad6b7169203331",
        True,
        True,
    )
    with pytest.raises(TraceparentError) as refused:
        read_traceparent("x")
    assert refused.value.kind == "malformed"
    with pytest.raises(TraceStateError) as unread:
        TraceState.read(["A=1"])
    assert unread.value.kind == "key"
    state = TraceState.read(["a=1,b=secret"])
    assert (str(state), repr(state)) == ("a=1,b=secret", "TraceState(['a', 'b'])")
    assert state == TraceState([("a", "1"), ("b", "secret")])
    assert hash(state) == hash(TraceState([("a", "1"), ("b", "secret")]))
    assert state != "a=1"
    received = SpanContext.received([("TraceParent", PARENT), ("tracestate", "a=1")])
    assert received is not None
    assert received.carried() == [("traceparent", PARENT), ("tracestate", "a=1")]
    assert "secret" not in repr(SpanContext("a" * 32, "b" * 16, False, False, state))
    assert SpanContext.received([]) is None


def test_a_span_says_what_it_is_until_it_ends() -> None:
    clock = Clock()
    tracer = Tracer(
        "notes",
        Endpoint.json(COLLECTOR),
        Redactor(),
        resource={"version": "1"},
        limits=Limits(batch=1),
        scope=Scope("mine", "1.0"),
        clock=clock,
        random=lambda count: bytes([1] * count),
    )
    parent = tracer.carried_on([("traceparent", PARENT)])
    assert parent is not None
    begun = tracer.begin("work", "server", parent)
    assert begun is not None
    with begun as span:
        assert span.is_recording()
        span.name("renamed")
        span.set("password", "hunter2")
        span.set_all({"int": 1, "bool": True, "double": 0.5, "nan": math.nan, "up": math.inf, "down": -math.inf})
        lists: dict[str, Value] = {"texts": ["a", "b"], "ints": (1, 2), "flags": [True], "none": []}
        lists["doubles"] = [1, 0.5, math.nan]
        span.set_all(lists)
        span.status(Status.error("broke"))
        span.status(Status.OK)
        assert span.context.trace_id == parent.trace_id
        assert "hunter2" not in repr(span)
        clock.at = AT + timedelta(milliseconds=5)
    assert not span.is_recording()
    assert (Status.UNSET.code, Status.OK.code, Status.error("x").code, repr(Status.error("x"))) == (
        "unset",
        "ok",
        "error",
        "Status(error)",
    )
    with pytest.raises(TypeError):
        span.set_all([(1, "x")])  # type: ignore[list-item]
    with pytest.raises(TypeError):
        span.set("x", None)  # type: ignore[arg-type]
    for mixed in (["a", 1], [True, 1], [True, 0.5], ["a", 1, 0.5]):
        with pytest.raises(TypeError, match="a list says values of one kind"):
            span.set("x", mixed)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match="or a list of one of them"):
        span.set("x", [[1]])  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="request cannot be read"):
        span.set("x", 1 << 70)
    assert tracer.due()
    export = tracer.take()
    assert export is not None
    body = json.loads(export.body)
    sent = body["resourceSpans"][0]["scopeSpans"][0]
    assert sent["scope"] == {"name": "mine", "version": "1.0"}
    assert sent["spans"][0]["name"] == "renamed"
    assert {"key": "password", "value": {"stringValue": "[REDACTED]"}} in sent["spans"][0]["attributes"]
    lists = {
        said["key"]: said["value"]["arrayValue"]
        for said in sent["spans"][0]["attributes"]
        if "arrayValue" in said["value"]
    }
    assert lists == {
        "texts": {"values": [{"stringValue": "a"}, {"stringValue": "b"}]},
        "ints": {"values": [{"intValue": "1"}, {"intValue": "2"}]},
        "flags": {"values": [{"boolValue": True}]},
        "doubles": {"values": [{"doubleValue": 1}, {"doubleValue": 0.5}, {"doubleValue": "NaN"}]},
        "none": {},
    }
    assert tracer.settle(export, Sent(200, (), b'{"partialSuccess":{"rejectedSpans":"1"}}')) == 0
    assert tracer.counts().rejected == 1
    assert repr(tracer) == "Tracer(Counts(ended=1, dropped=0, undrawn=0, sent=0, rejected=1, failed=0), pending=0)"


def test_a_span_with_no_random_bytes_is_not_begun() -> None:
    def broken(count: int) -> bytes:
        raise OSError("no source")

    tracer = Tracer("notes", Endpoint.json(COLLECTOR), Redactor(), restarting=True, random=broken)
    assert tracer.begin("x") is None
    assert tracer.counts().undrawn == 1
    assert tracer.carried_on([("traceparent", PARENT)]) is None
    assert tracer.take() is None
    with pytest.raises(ValueError, match="kind is none of"):
        tracer.begin("x", "worker")  # type: ignore[arg-type]


def test_a_flush_sends_a_batch_at_a_time_and_stops_at_the_first_that_failed() -> None:
    tracer = Tracer("notes", Endpoint.json(COLLECTOR), Redactor(), limits=Limits(batch=2))
    for name in ("one", "two", "three"):
        begun = tracer.begin(name)
        assert begun is not None
        begun.end()
    seen: list[int] = []

    def send(export: Export) -> Sent:
        seen.append(export.records)
        return Sent(200, body=b"{}")

    assert tracer.flush(send) == 3
    assert seen == [2, 1]
    assert tracer.flush(send) == 0
    for name in ("four", "five", "six"):
        begun = tracer.begin(name)
        assert begun is not None
        begun.end()

    def unanswered(export: Export) -> Sent:
        raise Unanswered("timed_out")

    with pytest.raises(ExportError) as failed:
        tracer.flush(unanswered)
    assert (failed.value.kind, failed.value.records, failed.value.may_pass, failed.value.status) == (
        "unanswered",
        2,
        True,
        None,
    )

    def given_up(export: Export) -> Sent:
        raise RuntimeError("given up")

    with pytest.raises(RuntimeError, match="given up"):
        tracer.flush(given_up)
    assert tracer.counts().failed == 3
    logger = Logger("notes", Endpoint.json(COLLECTOR), Redactor())
    logger.emit("info", "x")
    with pytest.raises(ExportError) as refused:
        logger.flush(lambda export: Sent(503))
    assert (refused.value.kind, refused.value.status, refused.value.may_pass) == ("refused", 503, True)


@pytest.mark.parametrize(
    ("went", "ended"),
    [
        (timedelta(microseconds=1), 1_800_000_000_000_001_000),
        (timedelta(seconds=2), 1_800_000_002_000_000_000),
        (timedelta(seconds=-5), 1_800_000_000_000_000_000),
        (timedelta(days=365 * 7000), 1_800_000_000_000_000_000 + 2**63 - 1),
    ],
)
def test_a_span_lasts_as_long_as_its_clock_went_on(went: timedelta, ended: int) -> None:
    clock = Clock()
    tracer = Tracer("notes", Endpoint.json(COLLECTOR), Redactor(), clock=clock)
    span = tracer.begin("work")
    assert span is not None
    clock.at = AT + went
    span.end()
    export = tracer.take()
    assert export is not None
    assert f'"endTimeUnixNano":"{ended}"'.encode() in export.body


@pytest.mark.parametrize(
    ("wrong", "raised"),
    [(datetime(2027, 1, 15, 8), ValueError), (datetime.max.replace(tzinfo=UTC), ValueError), (1000.0, TypeError)],
    ids=["naive", "past the last", "a number"],
)
def test_a_clock_that_tells_no_instant_is_refused(wrong: Any, raised: type[Exception]) -> None:
    endpoint = Endpoint.json(COLLECTOR)
    clock = Clock()
    meter = Meter("notes", Redactor(), "delta", clock=clock)
    logger = Logger("notes", endpoint, Redactor(), clock=clock)
    tracer = Tracer("notes", endpoint, Redactor(), clock=clock)
    asks: list[Callable[[], object]] = [
        lambda: tracer.begin("work"),
        tracer.due,
        lambda: meter.take(endpoint),
        meter.prometheus,
        lambda: logger.emit("info", "x"),
        logger.due,
        lambda: Meter("notes", Redactor(), "delta", clock=clock),
    ]
    clock.at = wrong
    for ask in asks:
        with pytest.raises(raised):
            ask()


def test_a_meter_counts_measures_and_is_read_as_prometheus_does() -> None:
    clock = Clock()
    meter = Meter("notes", Redactor(), "cumulative", resource=[("region", "eu")], scope=Scope(), clock=clock)
    assert meter.temporality == "cumulative"
    counter = meter.counter("requests")
    counter.add(2, {"route": "/"})
    with pytest.raises(ValueError, match="a counter adds a whole number"):
        counter.add(-1)
    with pytest.raises(ValueError, match="a counter adds a whole number"):
        counter.add(True)
    histogram = meter.histogram("sizes", bounds=[2.0, math.nan, 1.0])
    histogram.record(1.5)
    meter.histogram("spread").record(3)
    assert (repr(counter), repr(histogram)) == ("Counter('requests')", "Histogram('sizes')")
    clock.at = AT + timedelta(seconds=1)
    assert meter.prometheus().startswith('# TYPE requests_total counter\nrequests_total{route="/"} 2\n')
    endpoint = Endpoint.protobuf("https://collector.example/v1/metrics")
    assert meter.flush(endpoint, lambda export: Sent(200)) == 3
    export = meter.take(endpoint)
    assert export is not None
    assert meter.settle(export, Sent(200)) == 3
    assert meter.counts().sent == 6
    assert repr(meter).startswith("Meter(cumulative, Counts(")
    delta = Meter("notes", Redactor(), "delta", limits=Limits(series=2))
    assert delta.take(endpoint) is None
    redactor = Redactor()
    with pytest.raises(ValueError, match="temporality is none of"):
        Meter("notes", redactor, "weekly")  # type: ignore[arg-type]


@pytest.mark.parametrize("most", [0, 64, 65, 2**64 - 1])
def test_a_counter_adds_what_64_bits_hold(most: int) -> None:
    meter = Meter("notes", Redactor(), "cumulative")
    meter.counter("bytes").add(most)
    # A sum is written as OTLP has a whole number, which has a sign.
    assert f"\nbytes_total {min(most, 2**63 - 1)}\n" in meter.prometheus()


@pytest.mark.parametrize("past", [-1, 2**64])
def test_a_counter_refuses_what_64_bits_do_not_hold(past: int) -> None:
    said = f"a counter adds a whole number from 0 to 18446744073709551615, not {past}"
    counter = Meter("notes", Redactor(), "delta").counter("bytes")
    with pytest.raises(ValueError, match=f"^{said}$"):
        counter.add(past)


def test_a_logger_keeps_each_record_in_the_span_it_was_written_in() -> None:
    clock = Clock()
    logger = Logger("notes", Endpoint.grpc("https://collector.example:4317", "logs"), Redactor(), clock=clock)
    logger.emit("warn", "password=hunter2", {"a": 1}, read_traceparent(PARENT))
    assert logger.pending() == 1
    assert not logger.due()
    clock.at = AT + timedelta(seconds=10)
    assert logger.due()
    with pytest.raises(ValueError, match="severity is none of"):
        logger.emit("loud", "x")  # type: ignore[arg-type]
    export = logger.take()
    assert export is not None
    assert b"hunter2" not in export.body
    assert export.url.expose().endswith("/opentelemetry.proto.collector.logs.v1.LogsService/Export")
    assert logger.settle(export, Sent(200, [("grpc-status", "0")])) == 1
    assert repr(logger) == "Logger(Counts(ended=1, dropped=0, undrawn=0, sent=1, rejected=0, failed=0), pending=0)"
    with pytest.raises(ValueError, match="signal is none of"):
        Endpoint.grpc("https://collector.example", "spans")  # type: ignore[arg-type]


def test_a_flush_stops_where_nothing_is_left_to_take() -> None:
    tracer = Tracer("notes", Endpoint.json(COLLECTOR), Redactor(), limits=Limits(batch=1))
    for name in ("one", "two"):
        begun = tracer.begin(name)
        assert begun is not None
        begun.end()

    def send(export: Export) -> Sent:
        # Another sender takes what is left meanwhile.
        tracer.take()
        return Sent(200, body=b"{}")

    assert tracer.flush(send) == 1


@pytest.mark.parametrize(("batch", "exports"), [(0, [1] * 5), (1, [1] * 5), (2, [2] * 3), (5, [5])])
def test_a_flush_sends_what_was_held_as_it_was_called_and_no_batch_after(batch: int, exports: list[int]) -> None:
    endpoint = Endpoint.json(COLLECTOR)
    tracer = Tracer("notes", endpoint, Redactor(), limits=Limits(batch=batch))
    logger = Logger("notes", endpoint, Redactor(), limits=Limits(batch=batch))

    def end() -> None:
        begun = tracer.begin("work")
        assert begun is not None
        begun.end()

    def emit() -> None:
        logger.emit("info", "x")

    for kept, keep in ((tracer, end), (logger, emit)):
        for _ in range(5):
            keep()
        sent: list[int] = []

        def send(export: Export, sent: list[int] = sent, keep: Callable[[], None] = keep) -> Sent:
            # As many are kept meanwhile, which fill the last batch.
            for _ in range(export.records):
                keep()
            sent.append(export.records)
            return Sent(200, body=b"{}")

        assert kept.flush(send) == sum(exports)
        assert sent == exports
        assert kept.pending() == 5


def test_an_endpoint_says_how_what_is_sent_to_it_is_written() -> None:
    assert Endpoint.json(COLLECTOR).encoding == "json"
    assert Endpoint.protobuf(COLLECTOR).encoding == "protobuf"


def test_what_is_made_of_nothing_held_is_made_from_one_as_from_its_class() -> None:
    endpoint = Endpoint.json(COLLECTOR)
    made = (endpoint.json(COLLECTOR), endpoint.protobuf(COLLECTOR), endpoint.grpc(COLLECTOR, "traces"))
    assert [one.encoding for one in made] == ["json", "protobuf", "grpc"]
    state = TraceState().read(["a=1"])
    assert state == TraceState([("a", "1")])
    context = SpanContext("a" * 32, "b" * 16, False, False, state)
    assert context.received([("traceparent", PARENT)]) == read_traceparent(PARENT)
    assert Status.OK.error("broke").code == "error"
