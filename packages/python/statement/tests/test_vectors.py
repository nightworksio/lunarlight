"""Every vector of ``vectors/statement/``, answered through this package as
the bridge's own runner answers it. A vector's input names the file it
reads beside it."""

from __future__ import annotations

import json
from typing import Any

from lunarlight.statement import Options, Unreadable, detect, read
from lunarlight_testing import answer_every, files


def options(given: dict[str, Any]) -> Options:
    """The options of ``given``: a year left out is the year 0, as the
    crate's runner reads it."""
    named = {name: given[name] for name in ("limits", "format") if name in given}
    return Options(given.get("year", 0), **named)


def answer(given: dict[str, Any], data: bytes) -> Any:
    """The answer this package gives ``given`` about ``data``, in the shape
    of its ``expect``."""
    op = given["op"]
    if op == "detect":
        return {"ok": detect(data)}
    if op == "options":
        # The options alone: what they are refused with, or nothing where
        # they are taken and the file is what fails.
        try:
            read(b"", options(given))
        except ValueError as refused:
            return {"ok": str(refused)}
        except Unreadable:
            return {"ok": None}
        return {"ok": None}
    try:
        found = read(data, options(given))
    except Unreadable as refused:
        return {"error": refused.kind}
    if isinstance(given.get("format"), str):
        assert found.format == given["format"]
        assert detect(data) == given["format"]
    return {"ok": found.statements if op == "read" else found.checks}


def test_every_vector_is_answered_as_it_expects() -> None:
    every = dict(files("statement"))
    read_files: set[str] = set()

    def one(case: str) -> tuple[Any, Any]:
        held = json.loads(every[f"{case}.json"])
        given = held["input"]
        file = given.get("file")
        if file is None:
            return held["expect"], answer(given, b"")
        directory = case.rpartition("/")[0]
        named = f"{directory}/{file}"
        assert named in every, f"{named} is no file"
        read_files.add(named)
        return held["expect"], answer(given, every[named])

    cases = [name.removesuffix(".json") for name in every if name.endswith(".json")]
    assert answer_every(((case, case) for case in cases), one) > 0
    assert read_files, "no vector read a file"
