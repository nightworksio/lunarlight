"""What trace refuses, and why: each failure of the engine as the exception
of its kind."""

from __future__ import annotations

from typing import Final

from lunarlight_native import Failed, Refusal, Refusing


class TraceparentError(Refusal, ValueError):
    """A ``traceparent`` that cannot be read, by its kind: ``malformed``,
    ``forbidden_version``, ``trailing``, ``zero_trace_id`` or
    ``zero_parent_id``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


class TraceStateError(Refusal, ValueError):
    """A ``tracestate`` that cannot be read, by its kind: ``member``,
    ``key``, ``value``, ``repeated`` or ``too_many``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


class ExportError(Refusal):
    """Records the collector did not take, which are counted as failed and
    not sent again: ``unanswered``, ``refused`` or ``failed``, how many were
    lost, whether the next request may fare better, and the status the
    collector answered with where it answered. Its message never names the
    collector's address."""

    def __init__(self, kind: str, message: str, records: int, may_pass: bool, status: int | None) -> None:
        super().__init__(kind, message)
        self.records = records
        self.may_pass = may_pass
        self.status = status


class Unanswered(Refusal):
    """What a sender raises where the collector did not answer, by the way
    it went unanswered: ``unsendable``, ``refused``, ``unconnected``,
    ``broken`` or ``timed_out``."""

    def __init__(self, kind: str) -> None:
        super().__init__(kind, f"the collector did not answer ({kind})")


_TRACEPARENT_KINDS: Final = ("malformed", "forbidden_version", "trailing", "zero_trace_id", "zero_parent_id")
_TRACESTATE_KINDS: Final = ("member", "key", "value", "repeated", "too_many")


def _traceparent(said: Failed) -> TraceparentError:
    return TraceparentError(said.kind, said.message)


def _tracestate(said: Failed) -> TraceStateError:
    return TraceStateError(said.kind, said.message)


def _export(said: Failed) -> ExportError:
    return ExportError(
        said.kind,
        said.message,
        int(said.detail["records"]),
        bool(said.detail["may_pass"]),
        said.detail.get("status"),
    )


refusing: Final = Refusing(
    {
        **dict.fromkeys(_TRACEPARENT_KINDS, _traceparent),
        **dict.fromkeys(_TRACESTATE_KINDS, _tracestate),
        **dict.fromkeys(("unanswered", "refused", "failed"), _export),
    }
)
"""What each call of this package is made in."""
