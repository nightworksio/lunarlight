"""Traces, metrics and logs as OpenTelemetry carries them, each text through
a redactor first, so that nothing a service says of its work carries a
credential, with the engine of the Rust crate ``lunarlight-trace``, reached
through ``lunarlight-native``.

:func:`read_traceparent`, :meth:`TraceState.read` and
:meth:`SpanContext.received` read W3C Trace Context's headers, and
:meth:`SpanContext.carried` writes the headers a request it sends carries a
trace on in. A :class:`Tracer` begins each :class:`Span` and keeps it once
it ends, a :class:`Meter` counts with a :class:`Counter` and measures with
a :class:`Histogram`, and a :class:`Logger` keeps each record of a
severity: each text passes through the :class:`~lunarlight.redact.Redactor`
each is made with. What is held is taken as an :class:`Export`, the request
that sends it to the :class:`Endpoint`, OTLP over HTTP in JSON or in
protobuf, or over gRPC; the caller's client sends it and hands its answer,
a :class:`Sent`, to ``settle``, or ``flush`` does both through a sender.
:class:`Limits` keeps how much is held.

An endpoint's whole address and its headers are secrets: an endpoint and an
export show the host alone, and the address and each header that holds a
secret leave an export as a :class:`~lunarlight.secret.Secret`. Each reads
the time from its clock, the milliseconds since the Unix epoch, and draws
a span's ids from its source of random bytes, both the host's where none
is given.
"""

from __future__ import annotations

import contextlib
import json
import math
import os
import time
from collections.abc import Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass
from typing import Any, ClassVar, Final, Literal, NamedTuple, TypeVar, final

import lunarlight_native
from lunarlight.redact import Redactor
from lunarlight.secret import Secret
from lunarlight_native import Failed, Failure, Fault, whole
from lunarlight_native import _native as native

__all__ = [
    "DEFAULT_BOUNDS",
    "ENCODINGS",
    "KINDS",
    "MOST_ANSWER",
    "MOST_MEMBERS",
    "OVERFLOW",
    "SCOPE",
    "SECONDS_BOUNDS",
    "SERVICE",
    "SEVERITIES",
    "SIGNALS",
    "TEMPORALITIES",
    "TRACEPARENT",
    "TRACESTATE",
    "VERSION",
    "Counter",
    "Counts",
    "Endpoint",
    "Export",
    "ExportError",
    "Histogram",
    "Limits",
    "Logger",
    "Meter",
    "Scope",
    "Sent",
    "Span",
    "SpanContext",
    "Status",
    "TraceState",
    "TraceStateError",
    "TraceparentError",
    "Tracer",
    "Unanswered",
    "read_traceparent",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("trace", VERSION)

TRACEPARENT: Final = "traceparent"
"""The header a trace is carried on in."""

TRACESTATE: Final = "tracestate"
"""The header that carries what the services of a trace keep of their own."""

MOST_MEMBERS: Final = 32
"""The most members a ``tracestate`` holds."""

MOST_ANSWER: Final = 64 << 10
"""The most bytes of a collector's answer that are read."""

OVERFLOW: Final = "otel.metric.overflow"
"""The attribute a point is counted under once a metric holds as many sets
of attributes as its limits allow."""

SERVICE: Final = "service.name"
"""The attribute of the resource that names the service."""

SCOPE: Final = "lunarlight-trace"
"""The scope everything is written under, unless another is given."""

DEFAULT_BOUNDS: Final = (
    0.0,
    5.0,
    10.0,
    25.0,
    50.0,
    75.0,
    100.0,
    250.0,
    500.0,
    750.0,
    1000.0,
    2500.0,
    5000.0,
    7500.0,
    10000.0,
)
"""The bounds of a histogram's buckets where none are given, as OpenTelemetry
has them."""

SECONDS_BOUNDS: Final = (0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0)
"""The bounds OpenTelemetry's semantic conventions give a duration in
seconds."""

Kind = Literal["internal", "server", "client", "producer", "consumer"]
"""What a span is to the work around it."""

KINDS: Final[tuple[Kind, ...]] = ("internal", "server", "client", "producer", "consumer")
"""Every kind of span, in the order OTLP numbers them."""

Severity = Literal["trace", "debug", "info", "warn", "error", "fatal"]
"""How much a log record matters."""

SEVERITIES: Final[tuple[Severity, ...]] = ("trace", "debug", "info", "warn", "error", "fatal")
"""Every severity, from the least."""

Temporality = Literal["delta", "cumulative"]
"""What a metric's points count: what came since it was last read, or
everything since the meter started."""

TEMPORALITIES: Final[tuple[Temporality, ...]] = ("delta", "cumulative")
"""Every temporality, in the order OTLP numbers them."""

Encoding = Literal["json", "protobuf", "grpc"]
"""How what is sent is written."""

ENCODINGS: Final[tuple[Encoding, ...]] = ("json", "protobuf", "grpc")
"""Every encoding."""

Signal = Literal["traces", "metrics", "logs"]
"""What a service says of its work, each sent apart."""

SIGNALS: Final[tuple[Signal, ...]] = ("traces", "metrics", "logs")
"""Every signal, in the order OTLP numbers them."""

One = str | bool | int | float
"""A text, a flag, a whole number of 64 bits or a double."""

Value = One | Sequence[str] | Sequence[bool] | Sequence[int] | Sequence[float]
"""What an attribute says: a text, a flag, a whole number of 64 bits or a
double, or a list or a tuple of values of one of these kinds. A whole number
among doubles is a double, as Python takes one for the other."""

Attributes = Mapping[str, Value] | Iterable[tuple[str, Value]]
"""Attributes, by key."""


class TraceparentError(ValueError):
    """A ``traceparent`` that cannot be read, by its kind: ``malformed``,
    ``forbidden_version``, ``trailing``, ``zero_trace_id`` or
    ``zero_parent_id``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


class TraceStateError(ValueError):
    """A ``tracestate`` that cannot be read, by its kind: ``member``,
    ``key``, ``value``, ``repeated`` or ``too_many``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


class ExportError(Exception):
    """Records the collector did not take, which are counted as failed and
    not sent again: ``unanswered``, ``refused`` or ``failed``, how many were
    lost, whether the next request may fare better, and the status the
    collector answered with where it answered. Its message never names the
    collector's address."""

    def __init__(self, kind: str, message: str, records: int, may_pass: bool, status: int | None) -> None:
        super().__init__(message)
        self.kind = kind
        self.records = records
        self.may_pass = may_pass
        self.status = status


class Unanswered(Exception):
    """What a sender raises where the collector did not answer, by the way
    it went unanswered: ``unsendable``, ``refused``, ``unconnected``,
    ``broken`` or ``timed_out``."""

    def __init__(self, kind: str) -> None:
        super().__init__(f"the collector did not answer ({kind})")
        self.kind = kind


_TRACEPARENT_KINDS: Final = ("malformed", "forbidden_version", "trailing", "zero_trace_id", "zero_parent_id")
_TRACESTATE_KINDS: Final = ("member", "key", "value", "repeated", "too_many")


_Answer = TypeVar("_Answer")


def _called(call: Callable[[], _Answer]) -> _Answer:
    """What ``call`` answers, its failure raised as the exception of its
    kind."""
    try:
        return call()
    except Failure as failure:
        raise _refused(failure) from None


def _refused(failure: Failure) -> TraceparentError | TraceStateError | ExportError | Fault | ValueError:
    """The exception ``failure`` is, by its kind."""
    kinds: dict[str, Callable[[Failed], TraceparentError | TraceStateError | ExportError]] = {
        **{kind: (lambda said: TraceparentError(said.kind, said.message)) for kind in _TRACEPARENT_KINDS},
        **{kind: (lambda said: TraceStateError(said.kind, said.message)) for kind in _TRACESTATE_KINDS},
        **{
            kind: (
                lambda said: ExportError(
                    said.kind,
                    said.message,
                    int(said.detail["records"]),
                    bool(said.detail["may_pass"]),
                    said.detail.get("status"),
                )
            )
            for kind in ("unanswered", "refused", "failed")
        },
    }
    return lunarlight_native.error(failure, kinds)


@final
class TraceState:
    """What the services of a trace keep of their own, each under a key of
    its own, as a ``tracestate`` carries it. It shows its keys alone: a
    value is another service's."""

    __slots__ = ("_members",)

    def __init__(self, members: Iterable[tuple[str, str]] = ()) -> None:
        self._members = tuple(members)

    @staticmethod
    def read(values: Iterable[str]) -> TraceState:
        """The state the values of each header of the name say, in order.

        :raises TraceStateError: where a member cannot be read, a key is
            given twice, or there are more than :data:`MOST_MEMBERS`.
        """
        read = json.loads(_called(lambda: native.trace_tracestate(json.dumps(list(values)))))
        return TraceState((key, value) for key, value in read["members"])

    @property
    def members(self) -> tuple[tuple[str, str], ...]:
        """Each member, its key and its value, in order."""
        return self._members

    def __str__(self) -> str:
        return ",".join(f"{key}={value}" for key, value in self._members)

    def __repr__(self) -> str:
        return f"TraceState({[key for key, _ in self._members]!r})"

    def __eq__(self, other: object) -> bool:
        return isinstance(other, TraceState) and self._members == other._members

    def __hash__(self) -> int:
        return hash(self._members)


@final
@dataclass(frozen=True)
class SpanContext:
    """Where a span stands: the trace it is a part of, its own id, whether
    the trace is sampled, whether it is another service's, read from a
    request, and what the services of the trace keep of their own."""

    trace_id: str
    span_id: str
    sampled: bool
    remote: bool
    state: TraceState

    @staticmethod
    def received(headers: Iterable[tuple[str, str]]) -> SpanContext | None:
        """The context a request was sent with, its headers each a name and
        its value in the order they came: none where it carries no
        ``traceparent``, more than one, or one that cannot be read."""
        read = json.loads(native.trace_received(json.dumps([[name, value] for name, value in headers])))
        return None if read is None else _context(read)

    @property
    def traceparent(self) -> str:
        """Its ``traceparent``, of version ``00``."""
        return f"00-{self.trace_id}-{self.span_id}-{'01' if self.sampled else '00'}"

    def carried(self) -> list[tuple[str, str]]:
        """The headers a request carries it on to the service it is sent to
        in: its ``traceparent``, and its ``tracestate`` where it holds a
        member."""
        headers: list[list[str]] = json.loads(native.trace_carried(_handed(self)))
        return [(name, value) for name, value in headers]

    def __repr__(self) -> str:
        return (
            f"SpanContext(trace_id={self.trace_id!r}, span_id={self.span_id!r}, "
            f"sampled={self.sampled!r}, remote={self.remote!r}, state={self.state!r})"
        )


def _context(read: dict[str, Any]) -> SpanContext:
    """The context the bridge wrote as ``read``."""
    return SpanContext(
        read["trace_id"],
        read["span_id"],
        read["sampled"],
        read["remote"],
        TraceState((key, value) for key, value in read["members"]),
    )


def _handed(context: SpanContext) -> str:
    """``context`` as the bridge reads one back."""
    return json.dumps({"traceparent": context.traceparent, "tracestate": str(context.state), "remote": context.remote})


def read_traceparent(text: str) -> SpanContext:
    """The context a ``traceparent`` says, another service's: the space and
    the tab around it are passed over.

    :raises TraceparentError: where it is not of the form W3C Trace Context
        writes it in, is of the version ``ff``, is of version ``00`` with
        more after its flags, or names a trace or a parent that is all zero.
    """
    read = json.loads(_called(lambda: native.trace_traceparent(text)))
    return SpanContext(read["trace_id"], read["parent_id"], read["sampled"], True, TraceState())


def _attribute(key: str, value: Value) -> dict[str, Any]:
    """An attribute as the bridge reads one."""
    if not isinstance(key, str):
        raise TypeError("an attribute's key is a str")
    if not isinstance(value, (list, tuple)):
        kind, said = _said(value)
        return {"key": key, kind: said}
    values = [_said(one) for one in value]
    kinds = {kind for kind, _ in values}
    if kinds == {"int", "double"}:
        kinds = {"double"}
    if len(kinds) > 1:
        raise TypeError("a list says values of one kind")
    # An empty list says nothing of its kind, so it is one of texts.
    kind = next(iter(kinds), "text")
    return {"key": key, f"{kind}s": [said for _, said in values]}


def _said(value: object) -> tuple[str, One]:
    """The kind of ``value`` as the bridge names it, and the value as it
    reads it."""
    if isinstance(value, bool):
        return "bool", value
    if isinstance(value, int):
        return "int", value
    if isinstance(value, float):
        if math.isnan(value):
            return "double", "NaN"
        if math.isinf(value):
            return "double", "Infinity" if value > 0 else "-Infinity"
        return "double", value
    if isinstance(value, str):
        return "text", value
    raise TypeError("an attribute's value is a str, a bool, an int or a float, or a list of one of them")


def _attributes(attributes: Attributes) -> list[dict[str, Any]]:
    """``attributes`` as the bridge reads them."""
    pairs = attributes.items() if isinstance(attributes, Mapping) else attributes
    return [_attribute(key, value) for key, value in pairs]


def _now() -> float:
    """The host's clock: the milliseconds since the Unix epoch."""
    return time.time() * 1000


@final
@dataclass(frozen=True)
class Limits:
    """How much is kept, each left out the default: how many records are
    held, how many go in one export, how many attributes each keeps, how
    long a text is kept, in bytes, how long a record waits before it is due
    to be sent, and how many sets of attributes a metric keeps."""

    records: int = 2048
    batch: int = 512
    attributes: int = 128
    value: int = 4096
    wait_ms: int = 5000
    series: int = 2000

    def _written(self) -> dict[str, int]:
        return {
            "records": self.records,
            "batch": self.batch,
            "attributes": self.attributes,
            "value": self.value,
            "wait_ms": self.wait_ms,
            "series": self.series,
        }


@final
@dataclass(frozen=True)
class Scope:
    """The library that writes what is kept, and its version."""

    name: str = SCOPE
    version: str | None = None


@final
class Status:
    """How a span's work went: unset, ok, or an error with its words, which
    pass through the redactor. It shows its code alone."""

    __slots__ = ("_written",)

    UNSET: ClassVar[Status]
    OK: ClassVar[Status]

    def __init__(self, written: Any) -> None:
        self._written = written

    @staticmethod
    def error(words: str) -> Status:
        """The work failed, for the reason ``words`` give."""
        return Status({"error": words})

    @property
    def code(self) -> str:
        """``unset``, ``ok`` or ``error``."""
        return self._written if isinstance(self._written, str) else "error"

    def __repr__(self) -> str:
        return f"Status({self.code})"


Status.UNSET = Status("unset")
Status.OK = Status("ok")


class Counts(NamedTuple):
    """What came of what was kept so far: ended and kept, dropped as the
    queue was full, not begun as there were no random bytes, taken by the
    collector, rejected by it, and failed."""

    ended: int
    dropped: int
    undrawn: int
    sent: int
    rejected: int
    failed: int


def _counts(written: str) -> Counts:
    read = json.loads(written)
    return Counts(read["ended"], read["dropped"], read["undrawn"], read["sent"], read["rejected"], read["failed"])


@final
class Endpoint:
    """A collector's address for one signal, how what is sent to it is
    written, and the headers each request to it carries. The whole address
    and every header's value are secrets: it shows its encoding and its host
    alone."""

    __slots__ = ("_encoding", "_headers", "_native", "_signal", "_url")

    def __init__(
        self, encoding: Encoding, url: Secret | str, signal: Signal | None, headers: Sequence[tuple[str, Secret]]
    ) -> None:
        self._encoding = encoding
        self._url = url if isinstance(url, Secret) else Secret(url)
        self._signal = signal
        self._headers = tuple(headers)
        given: dict[str, Any] = {
            "encoding": encoding,
            "url": [{"secret": 0}],
            "headers": [[name, place + 1] for place, (name, _) in enumerate(self._headers)],
        }
        if signal is not None:
            given["signal"] = signal
        self._native = _called(lambda: native.TraceEndpoint(json.dumps(given), self._exposed()))

    def _exposed(self) -> list[str]:
        """The address and the value of each header, for the engine and
        nothing else: no frame that an error passes through holds them, as a
        traceback may show its locals."""
        return [self._url.expose(), *(value.expose() for _, value in self._headers)]

    @staticmethod
    def json(url: Secret | str) -> Endpoint:
        """The collector at ``url``, the whole address what is held is
        posted to as OTLP in JSON."""
        return Endpoint("json", url, None, ())

    @staticmethod
    def protobuf(url: Secret | str) -> Endpoint:
        """The collector at ``url``, posted to as OTLP in binary protobuf."""
        return Endpoint("protobuf", url, None, ())

    @staticmethod
    def grpc(origin: Secret | str, signal: Signal) -> Endpoint:
        """The collector at ``origin``, sent ``signal`` over gRPC, to the
        path of its service."""
        return Endpoint("grpc", origin, signal, ())

    def header(self, name: str, value: Secret) -> Endpoint:
        """The same, each request carrying the header ``name`` of ``value``
        beside the others."""
        if not isinstance(value, Secret):
            raise TypeError("a collector's header is a Secret")
        return Endpoint(self._encoding, self._url, self._signal, (*self._headers, (name, value)))

    @property
    def encoding(self) -> Encoding:
        """How what is sent to it is written."""
        return self._encoding

    @property
    def host(self) -> str:
        """The host its address names, without its port."""
        return self._native.host()

    def __repr__(self) -> str:
        # One that is refused is a local of the frame the refusal comes from,
        # and is shown with it, before the engine has read its host.
        host = self.host if hasattr(self, "_native") else "refused"
        return f"Endpoint({self._encoding}, {host})"

    def __reduce__(self) -> Any:
        raise TypeError("an Endpoint holds secrets, and is not pickled")


@final
class Export:
    """Records taken from a tracer, a meter or a logger, written as the
    request that sends them: its address and each header that holds a
    secret as a :class:`~lunarlight.secret.Secret`. It shows what and how
    many it sends, and its host."""

    __slots__ = ("body", "headers", "host", "method", "most", "records", "signal", "url")

    signal: Signal
    records: int
    host: str
    method: str
    url: Secret
    headers: tuple[tuple[str, Secret | str], ...]
    body: bytes
    most: int | None

    def __init__(self, held: native.Export) -> None:
        request = json.loads(held.request())
        secrets = list(map(Secret, held.expose_secrets()))

        def text(written: Any) -> Secret | str:
            if isinstance(written, str):
                return written
            place: int = written[0]["secret"]
            return secrets[place]

        url = text(request["url"])
        self.signal = next(signal for signal in SIGNALS if signal == held.signal())
        self.records = held.records()
        self.host = held.host()
        self.method = request["method"]
        self.url = url if isinstance(url, Secret) else Secret(url)
        self.headers = tuple((name, text(value)) for name, value in request["headers"])
        self.body = held.body()
        self.most = request["most"]

    def __repr__(self) -> str:
        return f"Export({self.records} {self.signal} to {self.host})"

    def __reduce__(self) -> Any:
        raise TypeError("an Export holds secrets, and is not pickled")


class Sent(NamedTuple):
    """What a collector answered a request with."""

    status: int
    headers: Sequence[tuple[str, str]] = ()
    body: bytes = b""


Send = Callable[[Export], Sent]
"""A client: it sends an export's request, and answers what the collector
answered, or raises :class:`Unanswered`."""


def _answer(answer: Sent | Unanswered) -> tuple[str, bytes]:
    """``answer`` as the bridge reads one, and its body."""
    if isinstance(answer, Unanswered):
        return json.dumps({"unanswered": answer.kind}), b""
    return json.dumps({"status": answer.status, "headers": [list(header) for header in answer.headers]}), answer.body


class _Settles:
    """What a tracer, a meter and a logger settle an answer through."""

    def _settled(self, held: Any, records: int, answer: Sent | Unanswered) -> int:
        written, body = _answer(answer)
        taken: int = _called(lambda: held.settle(records, written, body))
        return taken

    def _flushed(self, held: Any, rounds: int, take: Callable[[], Export | None], send: Send) -> int:
        """Sends what ``take`` takes through ``send``, at most ``rounds``
        times, and gives how many records the collector took."""
        sent = 0
        for _ in range(rounds):
            taken = take()
            if taken is None:
                break
            try:
                answer: Sent | Unanswered = send(taken)
            except Unanswered as unanswered:
                answer = unanswered
            except BaseException:
                # The records were taken for good: they are counted as failed.
                with contextlib.suppress(ExportError):
                    self._settled(held, taken.records, Unanswered("broken"))
                raise
            sent += self._settled(held, taken.records, answer)
        return sent


def _described(
    service: str, resource: Attributes, limits: Limits | None, scope: Scope | None, **more: Any
) -> dict[str, Any]:
    described: dict[str, Any] = {"service": service, "resource": _attributes(resource), **more}
    if limits is not None:
        described["limits"] = limits._written()
    if scope is not None:
        described["scope"] = {"name": scope.name, "version": scope.version}
    return described


@final
class Tracer(_Settles):
    """What begins spans and keeps them until they are sent to the
    collector. It sends nothing on its own: :meth:`flush` sends what is held
    through a sender. It shows what came of its spans so far."""

    __slots__ = ("_batch", "_clock", "_native", "_random")

    def __init__(
        self,
        service: str,
        endpoint: Endpoint,
        redactor: Redactor,
        *,
        resource: Attributes = (),
        limits: Limits | None = None,
        scope: Scope | None = None,
        restarting: bool = False,
        clock: Callable[[], float] = _now,
        random: Callable[[int], bytes] = os.urandom,
    ) -> None:
        described = _described(service, resource, limits, scope, restarting=restarting)
        self._native = _called(lambda: native.Tracer(json.dumps(described), endpoint._native, redactor._native))
        self._batch = (limits or Limits()).batch
        self._clock = clock
        self._random = random

    def begin(self, name: str, kind: Kind = "internal", parent: SpanContext | None = None) -> Span | None:
        """A span named ``name``, of ``kind``, begun now: a child of
        ``parent``, or the first span of a trace of its own. None where the
        host gave no random bytes to draw its ids from, which is counted."""
        begun = {"name": name, "kind": kind, "parent": None if parent is None else json.loads(_handed(parent))}
        try:
            drawn = self._random(native.TRACE_MOST_DRAWN)
        except OSError:
            drawn = b""
        held = _called(lambda: self._native.begin(json.dumps(begun), drawn, self._clock()))
        return None if held is None else Span(held, self._clock)

    def carried_on(self, headers: Iterable[tuple[str, str]]) -> SpanContext | None:
        """The context of the trace a request carries on, its headers each a
        name and its value; none where it carries none, or the tracer begins
        a trace of its own for every request."""
        read = json.loads(self._native.carried_on(json.dumps([[name, value] for name, value in headers])))
        return None if read is None else _context(read)

    def counts(self) -> Counts:
        """What came of every span so far."""
        return _counts(self._native.counts())

    def pending(self) -> int:
        """How many spans have ended and are held, not sent yet."""
        return self._native.pending()

    def due(self) -> bool:
        """Whether what is held is due to be sent: a whole batch, or a span
        that has waited as long as the limits let it."""
        return self._native.due(self._clock())

    def take(self) -> Export | None:
        """The oldest spans held, a batch of them, written as the request
        that sends them; none where none is held."""
        held = self._native.take()
        return None if held is None else Export(held)

    def settle(self, export: Export, answer: Sent | Unanswered) -> int:
        """Counts what ``answer`` says came of ``export``, and gives how many
        spans the collector took.

        :raises ExportError: where the collector did not take them.
        """
        return self._settled(self._native, export.records, answer)

    def flush(self, send: Send) -> int:
        """Sends what is held through ``send``, a batch at a time, until what
        was held as it was called is sent, and gives how many spans the
        collector took.

        :raises ExportError: at the first batch that failed; what is held
            after it is left for the next call.
        """
        return self._flushed(self._native, math.ceil(self.pending() / self._batch), self.take, send)

    def __repr__(self) -> str:
        return f"Tracer({self.counts()!r}, pending={self.pending()})"


@final
class Span:
    """One piece of work a tracer began. What it is told is kept once it
    ends; nothing is told it after. It shows its context and nothing it was
    told."""

    __slots__ = ("_clock", "_native")

    def __init__(self, held: native.Span, clock: Callable[[], float]) -> None:
        self._native = held
        self._clock = clock

    @property
    def context(self) -> SpanContext:
        """Where it stands in its trace."""
        return _context(json.loads(self._native.context()))

    def is_recording(self) -> bool:
        """Whether what it is told is kept: it has not ended, and its trace
        is sampled."""
        return self._native.is_recording()

    def name(self, name: str) -> None:
        """Names it ``name``, in place of the name it was begun with."""
        self._native.name(whole(name))

    def set(self, key: str, value: Value) -> None:
        """Says ``value`` of it under ``key``, through the redactor."""
        self.set_all([(key, value)])

    def set_all(self, attributes: Attributes) -> None:
        """Says each of ``attributes`` of it, through the redactor."""
        written = json.dumps(_attributes(attributes))
        _called(lambda: self._native.set(written))

    def status(self, status: Status) -> None:
        """Says how it went."""
        self._native.status(json.dumps(status._written))

    def end(self) -> None:
        """Ends it now, keeping it to be sent where its trace is sampled."""
        self._native.end(self._clock())

    def __enter__(self) -> Span:
        return self

    def __exit__(self, *raised: object) -> None:
        self.end()

    def __repr__(self) -> str:
        return f"Span({self.context!r}, recording={self.is_recording()})"


@final
class Meter(_Settles):
    """What counts and measures a service's work, each set of attributes
    through the redactor. It shows its temporality and what came of what it
    sent."""

    __slots__ = ("_clock", "_native", "_temporality")

    def __init__(
        self,
        service: str,
        redactor: Redactor,
        temporality: Temporality,
        *,
        resource: Attributes = (),
        limits: Limits | None = None,
        scope: Scope | None = None,
        clock: Callable[[], float] = _now,
    ) -> None:
        described = _described(service, resource, limits, scope, temporality=temporality)
        self._native = _called(lambda: native.Meter(json.dumps(described), redactor._native, clock()))
        self._clock = clock
        self._temporality = temporality

    @property
    def temporality(self) -> Temporality:
        """What its points count."""
        return self._temporality

    def counter(self, name: str, description: str = "", unit: str = "") -> Counter:
        """The counter ``name``: one that only ever grows. Asked for again by
        the same name, the meter hands out the same one."""
        return Counter(self._native.counter(name, description, unit), name)

    def histogram(
        self, name: str, description: str = "", unit: str = "", bounds: Sequence[float] | None = None
    ) -> Histogram:
        """The histogram ``name``, its buckets bounded by ``bounds``: those
        that are numbers, in rising order, each once; :data:`DEFAULT_BOUNDS`
        where none are given. Asked for again by the same name, the meter
        hands out the same one, with the bounds it was first given."""
        written = "null" if bounds is None else json.dumps([float(bound) for bound in bounds if math.isfinite(bound)])
        return Histogram(self._native.histogram(name, description, unit, written), name)

    def take(self, endpoint: Endpoint) -> Export | None:
        """Every metric as it stands now, written as the request that sends
        it to ``endpoint``; none where there is no point to send."""
        held = self._native.take(endpoint._native, self._clock())
        return None if held is None else Export(held)

    def settle(self, export: Export, answer: Sent | Unanswered) -> int:
        """Counts what ``answer`` says came of ``export``, and gives how many
        points the collector took.

        :raises ExportError: where the collector did not take them.
        """
        return self._settled(self._native, export.records, answer)

    def flush(self, endpoint: Endpoint, send: Send) -> int:
        """Takes every metric and sends it to ``endpoint`` through ``send``,
        and gives how many points the collector took.

        :raises ExportError: where the collector did not take them.
        """
        return self._flushed(self._native, 1, lambda: self.take(endpoint), send)

    def counts(self) -> Counts:
        """What came of every point so far."""
        return _counts(self._native.counts())

    def prometheus(self) -> str:
        """Every metric as Prometheus' text, counted from when the meter
        started."""
        return self._native.prometheus(self._clock())

    def __repr__(self) -> str:
        return f"Meter({self._temporality}, {self.counts()!r})"


@final
class Counter:
    """A sum that only ever grows, told by its attributes. It shows its
    name."""

    __slots__ = ("_native", "name")

    def __init__(self, held: native.Counter, name: str) -> None:
        self._native = held
        self.name = name

    def add(self, value: int, attributes: Attributes = ()) -> None:
        """Adds ``value`` to the sum of the set ``attributes``.

        :raises ValueError: where ``value`` is no whole number from 0 to
            what 64 bits hold.
        """
        if isinstance(value, bool) or not isinstance(value, int) or not 0 <= value < 1 << 64:
            raise ValueError(f"a counter adds a whole number from 0 to {(1 << 64) - 1}, not {value!r}")
        written = json.dumps(_attributes(attributes))
        _called(lambda: self._native.add(value, written))

    def __repr__(self) -> str:
        return f"Counter({self.name!r})"


@final
class Histogram:
    """What is measured of each piece of work, in buckets, told by its
    attributes. It shows its name."""

    __slots__ = ("_native", "name")

    def __init__(self, held: native.Histogram, name: str) -> None:
        self._native = held
        self.name = name

    def record(self, value: float, attributes: Attributes = ()) -> None:
        """Counts ``value`` in the buckets of the set ``attributes``. A value
        that is no number, or is infinite, is passed over."""
        written = json.dumps(_attributes(attributes))
        _called(lambda: self._native.record(float(value), written))

    def __repr__(self) -> str:
        return f"Histogram({self.name!r})"


@final
class Logger(_Settles):
    """What writes a service's log records and keeps them until they are
    sent to its collector. It shows what came of its records so far."""

    __slots__ = ("_batch", "_clock", "_native")

    def __init__(
        self,
        service: str,
        endpoint: Endpoint,
        redactor: Redactor,
        *,
        resource: Attributes = (),
        limits: Limits | None = None,
        scope: Scope | None = None,
        clock: Callable[[], float] = _now,
    ) -> None:
        described = _described(service, resource, limits, scope)
        self._native = _called(lambda: native.Logger(json.dumps(described), endpoint._native, redactor._native))
        self._batch = (limits or Limits()).batch
        self._clock = clock

    def emit(
        self, severity: Severity, body: str, attributes: Attributes = (), context: SpanContext | None = None
    ) -> None:
        """Writes ``body``, of ``severity``, saying ``attributes`` beside it,
        in the span ``context`` stands for where there is one: each text
        through the redactor."""
        emitted = {
            "severity": severity,
            "body": body,
            "attributes": _attributes(attributes),
            "context": None if context is None else json.loads(_handed(context)),
        }
        _called(lambda: self._native.emit(json.dumps(emitted), self._clock()))

    def counts(self) -> Counts:
        """What came of every record so far."""
        return _counts(self._native.counts())

    def pending(self) -> int:
        """How many records are held, not sent yet."""
        return self._native.pending()

    def due(self) -> bool:
        """Whether what is held is due to be sent."""
        return self._native.due(self._clock())

    def take(self) -> Export | None:
        """The oldest records held, a batch of them, written as the request
        that sends them; none where none is held."""
        held = self._native.take()
        return None if held is None else Export(held)

    def settle(self, export: Export, answer: Sent | Unanswered) -> int:
        """Counts what ``answer`` says came of ``export``, and gives how many
        records the collector took.

        :raises ExportError: where the collector did not take them.
        """
        return self._settled(self._native, export.records, answer)

    def flush(self, send: Send) -> int:
        """Sends what is held through ``send``, a batch at a time, and gives
        how many records the collector took.

        :raises ExportError: at the first batch that failed.
        """
        return self._flushed(self._native, math.ceil(self.pending() / self._batch), self.take, send)

    def __repr__(self) -> str:
        return f"Logger({self.counts()!r}, pending={self.pending()})"
