"""What begins spans and keeps them, and a span."""

from __future__ import annotations

import json
import math
import os
from collections.abc import Callable, Iterable
from datetime import datetime, timedelta
from typing import Any, ClassVar, Final, Literal, final

from lunarlight.redact import Redactor
from lunarlight_native import _native as native
from lunarlight_native import asked_at, instant, shown, whole

from ._attributes import Attributes, Value, written_attributes
from ._context import SpanContext, read_context, written_context
from ._endpoint import Endpoint
from ._export import Counts, Export, Send, Sent, Settles, read_counts
from ._limits import Clock, Limits, Scope, description_of, now
from ._refused import Unanswered, refusing

Kind = Literal["internal", "server", "client", "producer", "consumer"]
"""What a span is to the work around it."""

KINDS: Final[tuple[Kind, ...]] = ("internal", "server", "client", "producer", "consumer")
"""Every kind of span, in the order OTLP numbers them."""

_LONGEST: Final = 2**63 - 1
"""The most nanoseconds a span is told it lasted, which are 292 years."""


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

    @shown
    def __repr__(self) -> str:
        return f"Status({self.code})"


Status.UNSET = Status("unset")
Status.OK = Status("ok")


@final
class Tracer(Settles):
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
        clock: Clock = now,
        random: Callable[[int], bytes] = os.urandom,
    ) -> None:
        described = description_of(service, resource, limits, scope, restarting=restarting)
        with refusing:
            self._native = native.Tracer(json.dumps(described), endpoint._native, redactor._native)
        self._batch = (limits or Limits()).batch
        self._clock = clock
        self._random = random

    def begin(self, name: str, kind: Kind = "internal", parent: SpanContext | None = None) -> Span | None:
        """A span named ``name``, of ``kind``, begun now: a child of
        ``parent``, or the first span of a trace of its own. None where the
        host gave no random bytes to draw its ids from, which is counted."""
        begun = {"name": name, "kind": kind, "parent": None if parent is None else json.loads(written_context(parent))}
        try:
            drawn = self._random(native.TRACE_MOST_DRAWN)
        except OSError:
            drawn = b""
        began = instant(self._clock())
        with refusing:
            held = self._native.begin(json.dumps(begun), drawn, asked_at(began))
        return None if held is None else Span(held, began, self._clock)

    def carried_on(self, headers: Iterable[tuple[str, str]]) -> SpanContext | None:
        """The context of the trace a request carries on, its headers each a
        name and its value; none where it carries none, or the tracer begins
        a trace of its own for every request."""
        with refusing:
            read = json.loads(self._native.carried_on(json.dumps([[name, value] for name, value in headers])))
        return None if read is None else read_context(read)

    def counts(self) -> Counts:
        """What came of every span so far."""
        with refusing:
            return read_counts(self._native.counts())

    def pending(self) -> int:
        """How many spans have ended and are held, not sent yet."""
        with refusing:
            return self._native.pending()

    def due(self) -> bool:
        """Whether what is held is due to be sent: a whole batch, half the
        bytes that may be held, or a span that waited as long as it may."""
        with refusing:
            return self._native.due(asked_at(self._clock()))

    def take(self) -> Export | None:
        """The oldest spans held, a batch of them, written as the request
        that sends them; none where none is held."""
        with refusing:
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

    @shown
    def __repr__(self) -> str:
        return f"Tracer({self.counts()!r}, pending={self.pending()})"


@final
class Span:
    """One piece of work a tracer began. What it is told is kept once it
    ends; nothing is told it after. It shows its context and nothing it was
    told."""

    __slots__ = ("_began", "_clock", "_native")

    def __init__(self, held: native.Span, began: datetime, clock: Clock) -> None:
        self._native = held
        self._began = began
        self._clock = clock

    @property
    def context(self) -> SpanContext:
        """Where it stands in its trace."""
        with refusing:
            return read_context(json.loads(self._native.context()))

    def is_recording(self) -> bool:
        """Whether what it is told is kept: it has not ended, and its trace
        is sampled."""
        with refusing:
            return self._native.is_recording()

    def name(self, name: str) -> None:
        """Names it ``name``, in place of the name it was begun with."""
        with refusing:
            self._native.name(whole(name))

    def set(self, key: str, value: Value) -> None:
        """Says ``value`` of it under ``key``, through the redactor."""
        self.set_all([(key, value)])

    def set_all(self, attributes: Attributes) -> None:
        """Says each of ``attributes`` of it, through the redactor."""
        written = json.dumps(written_attributes(attributes))
        with refusing:
            self._native.set(written)

    def status(self, status: Status) -> None:
        """Says how it went."""
        with refusing:
            self._native.status(json.dumps(status._written))

    def end(self) -> None:
        """Ends it now, keeping it to be sent where its trace is sampled. It
        lasted for as long as the clock went on since it was begun, to the
        microsecond, and for no time where the clock was set back."""
        lasted = (instant(self._clock()) - self._began) // timedelta(microseconds=1)
        with refusing:
            self._native.end(min(max(lasted, 0) * 1000, _LONGEST))

    def __enter__(self) -> Span:
        return self

    def __exit__(self, *raised: object) -> None:
        self.end()

    @shown
    def __repr__(self) -> str:
        return f"Span({self.context!r}, recording={self.is_recording()})"
