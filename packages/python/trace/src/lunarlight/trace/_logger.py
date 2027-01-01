"""What writes a service's log records and keeps them."""

from __future__ import annotations

import json
import math
from collections.abc import Callable
from typing import Final, Literal, final

from lunarlight.redact import Redactor
from lunarlight_native import _native as native
from lunarlight_native import shown

from ._attributes import Attributes, written_attributes
from ._context import SpanContext, written_context
from ._endpoint import Endpoint
from ._export import Counts, Export, Send, Sent, Settles, read_counts
from ._limits import Limits, Scope, description_of, now
from ._refused import Unanswered, refusing

Severity = Literal["trace", "debug", "info", "warn", "error", "fatal"]
"""How much a log record matters."""

SEVERITIES: Final[tuple[Severity, ...]] = ("trace", "debug", "info", "warn", "error", "fatal")
"""Every severity, from the least."""


@final
class Logger(Settles):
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
        clock: Callable[[], float] = now,
    ) -> None:
        described = description_of(service, resource, limits, scope)
        with refusing:
            self._native = native.Logger(json.dumps(described), endpoint._native, redactor._native)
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
            "attributes": written_attributes(attributes),
            "context": None if context is None else json.loads(written_context(context)),
        }
        with refusing:
            self._native.emit(json.dumps(emitted), self._clock())

    def counts(self) -> Counts:
        """What came of every record so far."""
        with refusing:
            return read_counts(self._native.counts())

    def pending(self) -> int:
        """How many records are held, not sent yet."""
        with refusing:
            return self._native.pending()

    def due(self) -> bool:
        """Whether what is held is due to be sent."""
        with refusing:
            return self._native.due(self._clock())

    def take(self) -> Export | None:
        """The oldest records held, a batch of them, written as the request
        that sends them; none where none is held."""
        with refusing:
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

    @shown
    def __repr__(self) -> str:
        return f"Logger({self.counts()!r}, pending={self.pending()})"
