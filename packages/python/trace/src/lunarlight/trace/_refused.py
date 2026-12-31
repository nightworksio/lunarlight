"""What trace refuses, and why: each failure of the engine as the exception
of its kind."""

from __future__ import annotations

from collections.abc import Callable
from typing import Final, TypeVar

import lunarlight_native
from lunarlight_native import Failed, Failure, Fault, Refusal


class TraceparentError(Refusal, ValueError):
    """A ``traceparent`` that cannot be read, by its kind: ``malformed``,
    ``forbidden_version``, ``trailing``, ``zero_trace_id`` or
    ``zero_parent_id``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


class TraceStateError(Refusal, ValueError):
    """A ``tracestate`` that cannot be read, by its kind: ``member``,
    ``key``, ``value``, ``repeated`` or ``too_many``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


class ExportError(Refusal):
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


def called(call: Callable[[], _Answer]) -> _Answer:
    """What ``call`` answers, its failure raised as the exception of its
    kind."""
    try:
        return call()
    except Failure as failure:
        raise refused(failure) from None


def refused(failure: Failure) -> TraceparentError | TraceStateError | ExportError | Fault | ValueError:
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
