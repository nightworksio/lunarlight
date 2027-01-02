"""How much is kept, by whom and since when: what a tracer, a meter and a
logger are each made with."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import asdict, dataclass
from datetime import UTC, datetime
from typing import Any, Final, TypeAlias, final

from ._attributes import Attributes, written_attributes

SCOPE: Final = "lunarlight-trace"
"""The scope everything is written under, unless another is given."""


Clock: TypeAlias = Callable[[], datetime]
"""What a tracer, a meter and a logger read the time from: called with
nothing, it answers the instant it is, a ``datetime`` with its offset from
UTC, of which a part of a millisecond is cut toward the past."""


def now() -> datetime:
    """The host's clock."""
    return datetime.now(UTC)


@final
@dataclass(frozen=True, slots=True)
class Limits:
    """How much is kept, each left out the default: the records held and in
    one export, a record's attributes, a text's bytes, a record's longest
    wait, a metric's sets of attributes, and the bytes of all that is held."""

    records: int = 2048
    batch: int = 512
    attributes: int = 128
    value: int = 4096
    wait_ms: int = 5000
    series: int = 2000
    bytes: int = 8 * 1024 * 1024

    def _written(self) -> dict[str, int]:
        return asdict(self)

    def _rounds(self, held: int) -> int:
        """How many exports ``held`` records are sent in, a batch in each:
        one record at the least, as the engine reads a batch of none."""
        return len(range(0, held, max(self.batch, 1)))


@final
@dataclass(frozen=True, slots=True)
class Scope:
    """The library that writes what is kept, and its version."""

    name: str = SCOPE
    version: str | None = None


def description_of(
    service: str, resource: Attributes, limits: Limits | None, scope: Scope | None, **more: Any
) -> dict[str, Any]:
    described: dict[str, Any] = {"service": service, "resource": written_attributes(resource), **more}
    if limits is not None:
        described["limits"] = limits._written()
    if scope is not None:
        described["scope"] = {"name": scope.name, "version": scope.version}
    return described
