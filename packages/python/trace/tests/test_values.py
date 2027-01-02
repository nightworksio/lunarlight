"""What the classes of a trace hold to: one that was refused says that it is not
made, one that is a value is not changed, and a setting is named."""

from __future__ import annotations

import pytest

from lunarlight import trace
from lunarlight.trace import Limits, Logger, Meter, Scope, SpanContext, Tracer, TraceState
from lunarlight_testing import by_name, unchanging, unmade


@pytest.mark.parametrize(
    "held",
    [Limits(), Scope(), SpanContext("a" * 32, "b" * 16, True, False, TraceState())],
    ids=lambda held: type(held).__name__,
)
def test_a_value_is_not_changed(held: object) -> None:
    assert unchanging(held)


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(trace) == {
        "Counter": "Counter(not made)",
        "Endpoint": "Endpoint(not made)",
        "Export": "Export(not made)",
        "Histogram": "Histogram(not made)",
        "Logger": "Logger(not made)",
        "Meter": "Meter(not made)",
        "Span": "Span(not made)",
        "SpanContext": "SpanContext(not made)",
        "Status": "Status(not made)",
        "TraceState": "TraceState(not made)",
        "Tracer": "Tracer(not made)",
    }


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Logger) == {"clock", "limits", "resource", "scope"}
    assert by_name(Meter) == {"clock", "limits", "resource", "scope"}
    assert by_name(Tracer) == {"clock", "limits", "random", "resource", "restarting", "scope"}
