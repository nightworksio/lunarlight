"""Where a span stands in its trace, and the headers W3C Trace Context
carries that in from one service to the next."""

from __future__ import annotations

import json
from collections.abc import Iterable
from dataclasses import dataclass
from typing import Any, Final, final

from lunarlight_native import _native as native
from lunarlight_native import shown

from ._refused import refusing

TRACEPARENT: Final = "traceparent"
"""The header a trace is carried on in."""

TRACESTATE: Final = "tracestate"
"""The header that carries what the services of a trace keep of their own."""

MOST_MEMBERS: Final = 32
"""The most members a ``tracestate`` holds."""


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
        with refusing:
            read = json.loads(native.trace_tracestate(json.dumps(list(values))))
        return TraceState((key, value) for key, value in read["members"])

    @property
    def members(self) -> tuple[tuple[str, str], ...]:
        """Each member, its key and its value, in order."""
        return self._members

    def __str__(self) -> str:
        return ",".join(f"{key}={value}" for key, value in self._members)

    @shown
    def __repr__(self) -> str:
        return f"TraceState({[key for key, _ in self._members]!r})"

    def __eq__(self, other: object) -> bool:
        return isinstance(other, TraceState) and self._members == other._members

    def __hash__(self) -> int:
        return hash(self._members)


@final
@dataclass(frozen=True, slots=True)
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
        with refusing:
            read = json.loads(native.trace_received(json.dumps([[name, value] for name, value in headers])))
        return None if read is None else read_context(read)

    @property
    def traceparent(self) -> str:
        """Its ``traceparent``, of version ``00``."""
        return f"00-{self.trace_id}-{self.span_id}-{'01' if self.sampled else '00'}"

    def carried(self) -> list[tuple[str, str]]:
        """The headers a request carries it on to the service it is sent to
        in: its ``traceparent``, and its ``tracestate`` where it holds a
        member."""
        with refusing:
            headers: list[list[str]] = json.loads(native.trace_carried(written_context(self)))
        return [(name, value) for name, value in headers]

    @shown
    def __repr__(self) -> str:
        return (
            f"SpanContext(trace_id={self.trace_id!r}, span_id={self.span_id!r}, "
            f"sampled={self.sampled!r}, remote={self.remote!r}, state={self.state!r})"
        )


def read_context(read: dict[str, Any]) -> SpanContext:
    """The context the bridge wrote as ``read``."""
    return SpanContext(
        read["trace_id"],
        read["span_id"],
        read["sampled"],
        read["remote"],
        TraceState((key, value) for key, value in read["members"]),
    )


def written_context(context: SpanContext) -> str:
    """``context`` as the bridge reads one back."""
    return json.dumps({"traceparent": context.traceparent, "tracestate": str(context.state), "remote": context.remote})


def read_traceparent(text: str) -> SpanContext:
    """The context a ``traceparent`` says, another service's: the space and
    the tab around it are passed over.

    :raises TraceparentError: where it is not of the form W3C Trace Context
        writes it in, is of the version ``ff``, is of version ``00`` with
        more after its flags, or names a trace or a parent that is all zero.
    """
    with refusing:
        read = json.loads(native.trace_traceparent(text))
    return SpanContext(read["trace_id"], read["parent_id"], read["sampled"], True, TraceState())
