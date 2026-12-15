"""What is written in two languages is the same in both: the crate's
tables say what it is."""

from __future__ import annotations

import dataclasses

from lunarlight.trace import (
    DEFAULT_BOUNDS,
    ENCODINGS,
    KINDS,
    MOST_ANSWER,
    MOST_MEMBERS,
    OVERFLOW,
    SCOPE,
    SECONDS_BOUNDS,
    SERVICE,
    SEVERITIES,
    SIGNALS,
    TEMPORALITIES,
    TRACEPARENT,
    TRACESTATE,
    Limits,
)
from lunarlight_testing import tables

CRATE = tables("trace")


def test_the_names_the_bounds_and_the_limits_are_the_crate_s() -> None:
    assert list(DEFAULT_BOUNDS) == CRATE["DEFAULT_BOUNDS"]
    assert list(SECONDS_BOUNDS) == CRATE["SECONDS_BOUNDS"]
    assert CRATE["MOST_ANSWER"] == MOST_ANSWER
    assert CRATE["MOST_MEMBERS"] == MOST_MEMBERS
    assert CRATE["OVERFLOW"] == OVERFLOW
    assert CRATE["SCOPE"] == SCOPE
    assert CRATE["SERVICE"] == SERVICE
    assert CRATE["TRACEPARENT"] == TRACEPARENT
    assert CRATE["TRACESTATE"] == TRACESTATE
    assert dataclasses.asdict(Limits()) == CRATE["LIMITS"]


def test_every_kind_severity_signal_encoding_and_temporality_is_the_crate_s() -> None:
    assert sorted(KINDS, key=CRATE["KINDS"].__getitem__) == list(KINDS)
    assert set(KINDS) == set(CRATE["KINDS"])
    assert sorted(SEVERITIES, key=lambda one: CRATE["SEVERITIES"][one]["number"]) == list(SEVERITIES)
    assert set(SEVERITIES) == set(CRATE["SEVERITIES"])
    assert set(SIGNALS) == set(CRATE["SIGNALS"])
    assert set(ENCODINGS) == set(CRATE["ENCODINGS"])
    assert [CRATE["TEMPORALITIES"][one] for one in TEMPORALITIES] == [1, 2]
