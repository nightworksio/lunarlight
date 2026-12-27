"""The vectors of ``vectors/problem/`` a binding answers, through this
package: ``document/`` as the exact text and the exit code, ``folded/`` the
list of problems, ``declared/`` the declaration and ``retry/`` the retry.
``told/`` is of messages in a reader's language, and the package takes
texts."""

from __future__ import annotations

import json
from datetime import timedelta
from typing import Any

from lunarlight.problem import (
    Backoff,
    Came,
    Declared,
    MemberError,
    OutOfRange,
    Problem,
    Remedy,
    Retry,
    Severity,
    State,
    Step,
    document,
    explained,
    folded,
)
from lunarlight_testing import answer_every, shared, vector


def declared(given: dict[str, Any]) -> Declared:
    """The declaration a vector writes."""
    parts = dict(given)
    if "severity" in parts:
        parts["severity"] = Severity(parts["severity"])
    return Declared(**parts)


def problem(given: dict[str, Any]) -> Problem:
    """The problem a vector writes."""
    parts = dict(given)
    parts["declared"] = declared(parts["declared"])
    if "retry_after_ms" in parts:
        parts["retry_after"] = timedelta(milliseconds=parts.pop("retry_after_ms"))
    if "cause" in parts:
        parts["cause"] = problem(parts["cause"])
    if "state" in parts:
        parts["state"] = State(parts["state"])
    parts["remedies"] = [Remedy(**one) for one in parts.get("remedies", [])]
    parts["steps"] = [
        Step(one["name"], Came(one["came"]), one.get("because"), one.get("lasting", False))
        for one in parts.get("steps", [])
    ]
    parts["members"] = [(name, value) for name, value in parts.get("members", [])]
    return Problem(**parts)


def retried(given: dict[str, Any]) -> dict[str, Any]:
    """What the retry a vector writes comes to."""
    tries, backoff = given["retry"], given["retry"].get("backoff")
    retry = Retry(tries["attempts"])
    if backoff is not None:
        waits = {name: timedelta(milliseconds=backoff[f"{name}_ms"]) for name in ("first", "longest")}
        retry = Retry(tries["attempts"], Backoff(**waits, jitter=backoff["jitter"]))
    wait, said = retry.after(given["attempt"], given["draw"])
    return {"wait_ms": None if wait is None else wait // timedelta(milliseconds=1), "said": said}


def answer(kind: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, a case of ``kind``."""
    if kind == "document":
        written = document(problem(given["problem"]))
        return {"document": json.loads(written.document), "text": written.document, "exit": written.exit}
    if kind == "folded":
        return [one._asdict() for one in folded(problem(one) for one in given["problems"])]
    if kind == "declared":
        return explained(declared(given))
    assert kind == "retry", f"no kind of case {kind}"
    return retried(given)


def test_every_vector_is_answered_as_it_expects() -> None:
    texts = {case: text for case, text in shared("problem") if not case.startswith("told/")}

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(texts[case], "problem", case)
        try:
            return expected, {"ok": answer(case.split("/")[0], given)}
        except (MemberError, OutOfRange) as refused:
            return expected, {"error": refused.kind}

    kinds = {case.split("/")[0] for case in texts}
    assert kinds == {"declared", "document", "folded", "retry"}
    answer_every(((case, case) for case in texts), one)
