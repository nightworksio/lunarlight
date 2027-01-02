"""Every vector of ``vectors/session/``, answered through this package as
the bridge's own runner answers it: every cookie's id and form token a
secret, handed beside the request."""

from __future__ import annotations

from datetime import datetime
from typing import Any

from lunarlight.secret import Secret
from lunarlight.session import SessionError, check, draw, key, read_key, standing
from lunarlight_testing import answer_every, files, vector

LARGEST_DOUBLE: int = 2**53
"""The first whole number past what a double holds apart from its
neighbour, which a vector writes tagged."""


def answer(case: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, in the shape of its
    ``expect``."""
    kind = case.split("/")[0]
    try:
        if kind == "id":
            drawn = draw(bytes.fromhex(given["drawn"]))
            return {"ok": {"id": drawn.id.expose(), "key": drawn.key}}
        if kind == "key":
            if "presented" in given:
                return {"ok": {"key": key(Secret(given["presented"]))}}
            return {"ok": {"key": read_key(given["written"])}}
        if kind == "standing":
            created, seen, now = (datetime.fromisoformat(given[name]) for name in ("created", "seen", "now"))
            stands = standing(created, seen, now, given.get("idle"), given.get("absolute"))
            left: Any = stands.left if stands.left < LARGEST_DOUBLE else {"$integer": str(stands.left)}
            return {"ok": {"standing": str(stands.stands), "left": left}}
        assert kind == "site", f"{case}: no such kind of case"
        form = given.get("form")
        tokens = None
        if form is not None:
            presented = form["presented"]
            tokens = (Secret(form["expected"]), None if presented is None else Secret(presented))
        sent = check(given["origins"], given["method"], given["site"], given["origin"], tokens)
        return {"ok": {"sent": str(sent)}}
    except SessionError as refused:
        return {"error": refused.kind}


def test_every_vector_is_answered_as_it_expects() -> None:
    every = dict(files("session"))
    cases = [name.removesuffix(".json") for name in every if name.endswith(".json")]

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(every[f"{case}.json"].decode(), "session", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 0
