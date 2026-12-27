"""What an attribute says, and how the engine is handed one."""

from __future__ import annotations

import json
import math
from collections.abc import Iterable, Mapping, Sequence
from typing import Any, Final

OVERFLOW: Final = "otel.metric.overflow"
"""The attribute a point is counted under once a metric holds as many sets
of attributes as its limits allow."""

SERVICE: Final = "service.name"
"""The attribute of the resource that names the service."""

One = str | bool | int | float
"""A text, a flag, a whole number of 64 bits or a double."""

Value = One | Sequence[str] | Sequence[bool] | Sequence[int] | Sequence[float]
"""What an attribute says: one, or a list or a tuple of ones of one kind. A
whole number among doubles is a double, as Python takes one for the other."""

Attributes = Mapping[str, Value] | Iterable[tuple[str, Value]]
"""Attributes, by key."""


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
    return {"key": key, f"{next(iter(kinds), 'text')}s": [said for _, said in values]}


def _said(value: object) -> tuple[str, One]:
    """The kind of ``value`` as the bridge names it, and the value it reads."""
    if isinstance(value, bool):
        return "bool", value
    if isinstance(value, int):
        return "int", value
    if isinstance(value, float):
        # Python's own JSON writes one that is no number by the bridge's names.
        return "double", value if math.isfinite(value) else json.dumps(value)
    if isinstance(value, str):
        return "text", value
    raise TypeError("an attribute's value is a str, a bool, an int or a float, or a list of one of them")


def written_attributes(attributes: Attributes) -> list[dict[str, Any]]:
    """``attributes`` as the bridge reads them."""
    pairs = attributes.items() if isinstance(attributes, Mapping) else attributes
    return [_attribute(key, value) for key, value in pairs]
