"""Every vector of ``vectors/cassette/``, answered through this package as
the crate's own runner answers it: each cassette read, replayed or scrubbed
as the vector asks. What an input holds is in ``vectors/cassette/README.md``."""

from __future__ import annotations

import base64
import json
from typing import Any

from lunarlight.cassette import (
    Body,
    Cassette,
    Exchange,
    Matching,
    ReadError,
    Refused,
    Renumbering,
    Replay,
    Request,
    Scrub,
    Strayed,
    TemplateError,
    Unanswered,
)
from lunarlight.redact import Shape
from lunarlight.secret import Secret
from lunarlight_testing import answer_every, files, shared, vector


def text(given: dict[str, Any], held: dict[str, bytes]) -> str:
    """The text of the cassette ``given`` holds or names."""
    if "file" in given:
        return held[given["file"].removeprefix("../")].decode()
    return json.dumps(given["cassette"])


def body(read: Body) -> dict[str, Any]:
    """A body a cassette holds, as a vector writes it."""
    if read.held is None:
        return {"omitted": read.omitted}
    try:
        return {"text": read.held.decode(), "scrubbed": read.scrubbed}
    except UnicodeDecodeError:
        return {"base64": base64.b64encode(read.held).decode(), "scrubbed": read.scrubbed}


def pairs(headers: tuple[tuple[str, str], ...]) -> list[list[str]]:
    return [[name, value] for name, value in headers]


def exchange(read: Exchange) -> dict[str, Any]:
    """An exchange as a vector writes it."""
    request, response = read.request, read.response
    answer: dict[str, Any] = {"failure": read.failure}
    if response is not None:
        answer = {
            "response": {"status": response.status, "headers": pairs(response.headers), "body": body(response.body)}
        }
    return {
        "request": {
            "method": request.method,
            "url": request.url,
            "headers": pairs(request.headers),
            "body": body(request.body),
        },
        **answer,
        "latency_ms": read.latency_ms,
        **({} if read.unconnected is None else {"unconnected": read.unconnected}),
    }


def holds(cassette: Cassette) -> dict[str, Any]:
    """What ``cassette`` holds, as a vector writes it."""
    return {"recorded_at": cassette.recorded_at, "exchanges": [exchange(one) for one in cassette.exchanges()]}


def strayed(replay: Replay) -> tuple[int, list[int]]:
    """How many requests ``replay`` held no answer to so far, and the places
    of the exchanges nothing asked for."""
    try:
        replay.finish()
    except Strayed as found:
        return len(found.unmatched), [one.place for one in found.unused]
    return 0, []


def replayed(given: dict[str, Any], cassette: Cassette) -> dict[str, Any]:
    """What a replay of ``cassette`` answers the requests of ``given``."""
    replay = Replay(
        cassette,
        matching=Matching(**given.get("matching", {})),
        repeating=given.get("repeating", False),
        in_order=given.get("in_order", False),
    )
    answers: list[Any] = []
    for asked in given["requests"]:
        before, _ = strayed(replay)
        request = Request(
            asked["method"],
            asked["url"],
            [(name, value) for name, value in asked.get("headers", [])],
            (asked.get("body") or "").encode(),
        )
        try:
            response = replay.send(request)
        except Unanswered as went:
            answers.append(None if strayed(replay)[0] > before else {"failure": went.kind})
        else:
            kept = None if response.body is None else response.body.decode()
            answers.append({"status": response.status, "headers": pairs(tuple(response.headers)), "body": kept})
    unmatched, unused = strayed(replay)
    return {"answers": answers, "unmatched": unmatched, "unused": unused}


def scrub(given: dict[str, Any]) -> Scrub:
    """The scrub a vector asks for: the shapes it names beside those that
    ship, the secrets it knows, and what it replaces, renumbers and keeps."""
    shapes = Shape.standard()
    for one in given.get("shapes", []):
        after = one.get("after")
        shapes.append(Shape(one["name"], one["pattern"]) if after is None else Shape.segment_after(one["name"], after))
    ids = given.get("renumbering")
    return Scrub(
        shapes=shapes,
        knowing=[Secret(value) for value in given.get("knowing", [])],
        replacing=[(Secret(name), to) for name, to in given.get("replacing", [])],
        renumbering=None if ids is None else Renumbering(**ids),
        keeping=given.get("keeping", []),
        showing=given.get("showing", []),
        at_most=given.get("at_most"),
    )


def answer(given: dict[str, Any], held: dict[str, bytes]) -> dict[str, Any]:
    """The answer this package gives ``given``. A file read within the
    reader's own limits is written again byte for byte."""
    written = text(given, held)
    cassette = Cassette(written, most_bytes=given.get("limits", {}).get("bytes"))
    if "file" in given and "limits" not in given:
        assert cassette.written() == written
    if "requests" in given:
        return replayed(given, cassette)
    if "scrub" in given:
        return holds(cassette.scrubbed(scrub(given["scrub"])))
    return holds(cassette)


def test_every_vector_is_answered_as_it_expects() -> None:
    texts, held = dict(shared("cassette")), dict(files("cassette"))

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(texts[case], "cassette", case)
        try:
            return expected, {"ok": answer(given, held)}
        except ReadError as unread:
            return expected, {"error": unread.kind} | ({} if unread.meant is None else {"meant": unread.meant})
        except (Refused, TemplateError) as refused:
            return expected, {"error": refused.kind}

    assert answer_every(((case, case) for case in texts), one) == 99
