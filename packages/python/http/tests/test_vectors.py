"""Every byte range of ``vectors/http/``, ``range/``, answered through this
package as the bridge's own runner answers it: each position and length a
vector writes as its decimal digits."""

from __future__ import annotations

from typing import Any

from lunarlight.http import (
    ContentRange,
    PartError,
    RangeError,
    answer_range,
    read_content_range,
    read_range,
    received_range,
    write_range,
)
from lunarlight_testing import answer_every, files, vector


def digits(number: int | None) -> str | None:
    """``number`` as a vector writes it."""
    return None if number is None else str(number)


def content(read: ContentRange) -> dict[str, Any]:
    """A ``Content-Range`` as a vector writes it."""
    return {
        "first": digits(read.first),
        "last": digits(read.last),
        "complete": digits(read.complete),
        "written": read.written,
    }


def read(field: str) -> Any:
    """A ``Range`` read, and written again from the ranges it was read as."""
    try:
        found = read_range(field)
    except RangeError as refused:
        return {"error": refused.kind, "at": refused.at}
    # A suffix of no bytes is read, as a server may be sent one, and never
    # written, as it asks for nothing.
    if field != "bytes=-0":
        assert write_range(found.ranges) == found.written
    ranges = [
        {"first": digits(one.first), "last": digits(one.last), "suffix": digits(one.suffix)} for one in found.ranges
    ]
    return {"ok": {"ranges": ranges, "written": found.written}}


def answer(case: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, in the shape of its
    ``expect``."""
    kind = case.split("/")[1]
    headers = [(name, value) for name, value in given.get("headers", [])]
    if kind == "read":
        return read(given["field"])
    if kind == "content":
        try:
            return {"ok": content(read_content_range(given["field"]))}
        except RangeError as refused:
            return {"error": refused.kind, "at": refused.at}
    if kind == "answer":
        answered = answer_range(given["method"], headers, int(given["length"]))
        part = answered.part
        shown = None if part is None else {name: str(value) for name, value in part._asdict().items()}
        return {"ok": {"status": answered.status, "content_range": answered.content_range, "part": shown}}
    assert kind == "received", f"{case}: no such kind of case"
    sent = given.get("asked")
    asked = None if sent is None else read_range(f"bytes={sent}").ranges[0]
    try:
        came = received_range(asked, given["status"], headers)
    except PartError as refused:
        return {"error": refused.kind}
    return {"ok": "whole" if came is None else content(came)}


def test_every_range_vector_is_answered_as_it_expects() -> None:
    every = dict(files("http"))
    cases = [name.removesuffix(".json") for name in every if name.startswith("range/") and name.endswith(".json")]

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(every[f"{case}.json"].decode(), "http", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 0
