"""What counts and measures a service's work."""

from __future__ import annotations

import json
import math
from collections.abc import Sequence
from typing import Final, Literal, final

from lunarlight.redact import Redactor
from lunarlight_native import _native as native
from lunarlight_native import asked_at, shown

from ._attributes import Attributes, written_attributes
from ._endpoint import Endpoint
from ._export import Counts, Export, Send, Sent, Settles, read_counts
from ._limits import Clock, Limits, Scope, description_of, now
from ._refused import Unanswered, refusing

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

_MOST: Final = 0xFFFF_FFFF_FFFF_FFFF
"""The most a counter adds at once, which is what 64 bits hold."""

Temporality = Literal["delta", "cumulative"]
"""What a metric's points count: what came since it was last read, or
everything since the meter started."""

TEMPORALITIES: Final[tuple[Temporality, ...]] = ("delta", "cumulative")
"""Every temporality, in the order OTLP numbers them."""


@final
class Meter(Settles):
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
        clock: Clock = now,
    ) -> None:
        described = description_of(service, resource, limits, scope, temporality=temporality)
        with refusing:
            self._native = native.Meter(json.dumps(described), redactor._native, asked_at(clock()))
        self._clock = clock
        self._temporality = temporality

    @property
    def temporality(self) -> Temporality:
        """What its points count."""
        return self._temporality

    def counter(self, name: str, description: str = "", unit: str = "") -> Counter:
        """The counter ``name``: one that only ever grows. Asked for again by
        the same name, the meter hands out the same one."""
        with refusing:
            return Counter(self._native.counter(name, description, unit), name)

    def histogram(
        self, name: str, description: str = "", unit: str = "", bounds: Sequence[float] | None = None
    ) -> Histogram:
        """The histogram ``name``, its buckets bounded by ``bounds``: those
        that are numbers, in rising order, each once; :data:`DEFAULT_BOUNDS`
        where none are given. Asked for again by the same name, the meter
        hands out the same one, with the bounds it was first given."""
        written = "null" if bounds is None else json.dumps([float(bound) for bound in bounds if math.isfinite(bound)])
        with refusing:
            return Histogram(self._native.histogram(name, description, unit, written), name)

    def take(self, endpoint: Endpoint) -> Export | None:
        """Every metric as it stands now, written as the request that sends
        it to ``endpoint``; none where there is no point to send."""
        with refusing:
            held = self._native.take(endpoint._native, asked_at(self._clock()))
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
        with refusing:
            return read_counts(self._native.counts())

    def prometheus(self) -> str:
        """Every metric as Prometheus' text, counted from when the meter
        started."""
        with refusing:
            return self._native.prometheus(asked_at(self._clock()))

    @shown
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
        if isinstance(value, bool) or not isinstance(value, int) or not 0 <= value <= _MOST:
            raise ValueError(f"a counter adds a whole number from 0 to {_MOST}, not {value!r}")
        written = json.dumps(written_attributes(attributes))
        with refusing:
            self._native.add(value, written)

    @shown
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
        written = json.dumps(written_attributes(attributes))
        with refusing:
            self._native.record(float(value), written)

    @shown
    def __repr__(self) -> str:
        return f"Histogram({self.name!r})"
