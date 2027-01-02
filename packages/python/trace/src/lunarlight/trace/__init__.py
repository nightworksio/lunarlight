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
the time from its clock, a ``datetime`` with its offset from UTC, and draws
a span's ids from its source of random bytes, both the host's where none
is given.
"""

from __future__ import annotations

from typing import Final

import lunarlight_native

from ._attributes import OVERFLOW, SERVICE, Attributes, Value
from ._context import MOST_MEMBERS, TRACEPARENT, TRACESTATE, SpanContext, TraceState, read_traceparent
from ._endpoint import ENCODINGS, SIGNALS, Encoding, Endpoint, Signal
from ._export import MOST_ANSWER, Counts, Export, Send, Sent
from ._limits import SCOPE, Clock, Limits, Scope
from ._logger import SEVERITIES, Logger, Severity
from ._meter import DEFAULT_BOUNDS, SECONDS_BOUNDS, TEMPORALITIES, Counter, Histogram, Meter, Temporality
from ._refused import ExportError, MisdirectedError, TraceparentError, TraceStateError, Unanswered
from ._tracer import KINDS, Kind, Span, Status, Tracer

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
    "Attributes",
    "Clock",
    "Counter",
    "Counts",
    "Encoding",
    "Endpoint",
    "Export",
    "ExportError",
    "Histogram",
    "Kind",
    "Limits",
    "Logger",
    "Meter",
    "MisdirectedError",
    "Scope",
    "Send",
    "Sent",
    "Severity",
    "Signal",
    "Span",
    "SpanContext",
    "Status",
    "Temporality",
    "TraceState",
    "TraceStateError",
    "TraceparentError",
    "Tracer",
    "Unanswered",
    "Value",
    "read_traceparent",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("trace", VERSION)
