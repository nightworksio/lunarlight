"""Every vector of ``vectors/redact/``, answered through this package as the
bridge's own runner answers it, and the constants of the crate's
``tables.json``. What an input holds is in ``vectors/redact/README.md``."""

from __future__ import annotations

import json
import sys
from collections.abc import Iterator
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.redact import (
    LONGEST_LINE,
    MARKER,
    MOST_REFERENCE_BYTES,
    MOST_REFERENCE_WORD_BYTES,
    Alike,
    Gate,
    Keys,
    Leak,
    Learned,
    Redactor,
    Report,
    RuleError,
    Shape,
    Stream,
    TooMany,
    is_reference,
    spellings,
    spellings_in_either_case,
)
from lunarlight.secret import REDACTED, Secret, SecretText
from lunarlight_testing import answer_every, described, repeated, shared, tables, texts, vector, without_seams

DEEPEST: int = 20_000
"""How deep Python reads and writes JSON here: the deepest vector nests 1500
levels, past Python's own bound."""


@pytest.fixture(autouse=True)
def deep() -> Iterator[None]:
    held = sys.getrecursionlimit()
    sys.setrecursionlimit(DEEPEST)
    yield
    sys.setrecursionlimit(held)


def keys(given: dict[str, Any]) -> Keys:
    """The keys of a vector's rules, as the PHP runner and the bridge read
    them: every set in its order, then the names, the words and the
    endings."""
    made = Keys.none()
    sets = {"credentials": Keys.credentials, "private_content": Keys.private_content, "settings": Keys.settings}
    for one in texts(given.get("sets")) or []:
        made = made.and_(sets[one]())
    return (
        made.named(*(texts(given.get("named")) or []))
        .holding(*(texts(given.get("holding")) or []))
        .ending(*(texts(given.get("ending")) or []))
    )


def shape(given: dict[str, Any]) -> Shape:
    if "after" in given:
        return Shape.segment_after(given["name"], given["after"])
    return Shape(given["name"], given["pattern"], given.get("proof"), given.get("checksum"))


def rules(given: dict[str, Any]) -> dict[str, Any]:
    """The rules of a vector, as this package's arguments: none is what
    ships."""
    held = given.get("rules") or {}
    made: dict[str, Any] = {}
    if "marker" in held:
        made["marker"] = held["marker"]
    if "keys" in held:
        made["keys"] = keys(held["keys"])
    if "shapes" in held:
        made["shapes"] = [shape(one) for one in held["shapes"]]
    if "named_known" in held:
        made["named_known"] = held["named_known"]
    made["known"] = []
    replaced: dict[str, list[Secret]] = {}
    for one in held.get("known") or []:
        under = replaced.setdefault(one["replacement"], []) if "replacement" in one else made["known"]
        under.append(Secret(one["value"], one.get("name")))
    if replaced:
        made["replaced"] = replaced
    if "shortest_known" in held:
        made["shortest_known"] = held["shortest_known"]
    if "references" in held:
        made["references"] = keys(held["references"])
    if "handed" in held:
        made["handed"] = [Secret(one) for one in held["handed"]]
    if "marker_key" in held:
        made["marker_key"] = Secret(held["marker_key"])
    return made


def millis(text: str) -> datetime:
    return datetime.fromisoformat(text)


def carried(given: dict[str, Any]) -> Secret:
    """The secret ``given`` names, carrying when it expires where it says."""
    secret = Secret(given["value"], given.get("name"))
    return secret.with_expires(millis(given["expires"])) if "expires" in given else secret


def gated(given: dict[str, Any]) -> Any:
    gate = Gate(Secret(one) for one in given["gate"])
    if "finds" in given:
        return gate.finds(given["finds"].encode())
    if "checked" in given:
        return {"text": gate.check(given["checked"]).text}
    return {"text": gate.redacted(Redactor(**rules(given)), given["redacted"]).text}


def compared(given: dict[str, Any]) -> Any:
    fresh = given.get("fresh") or {}
    alike = Alike(
        uuids=fresh.get("uuids", True) is not False,
        hex=fresh.get("hex", [32]),
        moments=fresh.get("moments", True) is not False,
    )
    return {"difference": alike.difference_json(json.dumps(given.get("held")), json.dumps(given.get("taken")))}


def learning(given: dict[str, Any]) -> Any:
    now: list[datetime] = []
    learned = learned_as(given, now)
    return [stepped(learned, now, step) for step in given["steps"]]


def learned_as(given: dict[str, Any], now: list[datetime]) -> Learned:
    """The values a vector learns, set as it says; its clock reads ``now``,
    which the steps move."""
    held = given["learned"]
    learned = Learned(held["shortest"], **rules(given))
    # A Learned is made with the system's clock, which `system` leaves.
    if "timed" not in held:
        learned = learned.for_good()
    elif held["timed"] != "system":
        now.append(millis(held["timed"]))
        learned = learned.timed(lambda: now[0])
    if "many" in held:
        learned = learned.crowded_past(held["many"])
    if "margin" in held:
        learned = learned.margin(held["margin"])
    if "retained" in held:
        learned = learned.retained(held["retained"])
    if held.get("spelled") is True:
        learned = learned.spelled()
    return learned


def stepped(learned: Learned, now: list[datetime], step: dict[str, Any]) -> Any:
    """What one step of a vector answers: what is held, or ``None`` for a
    step that answers nothing."""
    ((what, one),) = step.items()
    if what == "at" and one is None:
        # Past the last instant the engine reads, and read once.
        now[0] = datetime.max.replace(tzinfo=UTC)
        assert learned.crowded() is None
    elif what == "keep":
        learned.keep(carried(one))
    elif what == "keep_until":
        learned.keep_until(Secret(one["value"], one.get("name")), millis(one["expires"]))
    elif what == "sent":
        segments = [carried(piece["secret"]) if "secret" in piece else piece["plain"] for piece in one]
        learned.sent(SecretText(segments))
    elif what == "at":
        now[0] = millis(one)
    elif what == "crowded":
        return learned.crowded()
    elif what == "many":
        return learned.many()
    elif what == "text":
        report = Report()
        text = learned.redactor().text(one, report)
        return {"text": text, "report": dict(report)}
    else:
        raise AssertionError(f"{what} is no step")
    return None


def streamed(stream: Stream, pieces: list[bytes]) -> dict[str, Any]:
    out = b"".join(stream.push(piece) for piece in pieces) + stream.finish()
    return {"text": out.decode(), "report": dict(stream.report)}


def text(redactor: Redactor, given: str) -> dict[str, Any]:
    report = Report()
    once = redactor.text(given, report)
    answer = {"text": once, "report": dict(report)}
    again = Report()
    assert redactor.text(once, again) == once
    assert not again
    raw = given.encode()
    # A stream removes a line past its bound, and a text has none. So one that is
    # longer is read by a stream that holds all of it, cut at a few places.
    step = 1 if len(raw) <= LONGEST_LINE else len(raw) // 16 + 1
    for at in range(0, len(raw) + 1, step):
        stream = redactor.stream(max(len(raw), LONGEST_LINE))
        assert streamed(stream, [raw[:at], raw[at:]]) == answer, f"cut at {at}"
    return answer


def value(redactor: Redactor, given: Any) -> dict[str, Any]:
    report = Report()
    once = redactor.value(given, report)
    again = Report()
    assert redactor.value(once, again) == once
    assert not again
    return {"value": once, "report": dict(report)}


def nest(given: dict[str, Any]) -> Any:
    """The value ``given`` describes, made one level at a time."""
    made = given["value"]
    for _ in range(given["levels"]):
        made = [made] if given["within"] == "list" else {"a": made}
    under = given.get("under")
    return made if under is None else {under: made}


def redacted(given: dict[str, Any]) -> Any:
    redactor = Redactor(**rules(given))
    if given.get("left_out") is True:
        return redactor.left_out
    if "value" in given:
        return value(redactor, given["value"])
    if "nested" in given:
        answer = value(redactor, nest(given["nested"]))
        return {"nested": described(given["nested"], answer["value"]), "report": answer["report"]}
    if "repeated" in given:
        held = given["repeated"]
        answer = value(redactor, [held["value"]] * held["times"])
        return {"repeated": repeated(answer["value"]), "report": answer["report"]}
    if isinstance(given.get("text"), str):
        return text(redactor, given["text"])
    if isinstance(given.get("taken"), str):
        return {
            "text": redactor.text(given["taken"]),
            "taken": [secret.expose() for secret in redactor.taken(given["taken"])],
        }
    if isinstance(given.get("scan"), str):
        return [found._asdict() for found in redactor.scan(given["scan"])]
    if "pieces" in given:
        pieces = texts(given["pieces"])
        assert pieces is not None
        longest = given.get("longest_line", LONGEST_LINE)
        return streamed(redactor.stream(longest), [piece.encode() for piece in pieces])
    lines = texts(given.get("lines"))
    assert lines, "there is nothing to redact"
    return [line for line in lines if redactor.text(line) != line]


def answer(given: dict[str, Any]) -> Any:
    """What this package answers for ``given``, or the kind it refuses it
    with."""
    try:
        if isinstance(given.get("spell"), str):
            secret = Secret(given["spell"])
            return {
                "ok": {
                    "spellings": [one.expose() for one in spellings(secret)],
                    "either_case": [one.expose() for one in spellings_in_either_case(secret)],
                }
            }
        if isinstance(given.get("reference"), str):
            return {"ok": {"is": is_reference(given["reference"])}}
        if isinstance(given.get("holds"), str):
            return {"ok": {"is": keys(given["keys"]).holds(given["holds"])}}
        if "gate" in given:
            return {"ok": gated(given)}
        if "alike" in given:
            return {"ok": compared(given["alike"])}
        if "learned" in given:
            return {"ok": learning(given)}
        return {"ok": redacted(given)}
    except (RuleError, TooMany, Leak) as refused:
        return {"error": refused.kind}
    except ValueError:
        # A setting of the values learned that the engine cannot take.
        return {"error": "request"}


def test_every_vector_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, written = case_text
        given, expected = vector(without_seams(written), "redact", case)
        return expected, answer(given)

    assert answer_every(((case, (case, written)) for case, written in shared("redact")), one) > 0


def test_the_constants_are_the_crates() -> None:
    held = tables("redact")
    assert held["LONGEST_LINE"] == LONGEST_LINE
    assert MARKER == REDACTED
    assert [one.name for one in Shape.standard()] == [row[0] for row in held["SHAPES"]]
    assert held["MARGIN_SECONDS"] == Learned.MARGIN_SECONDS
    assert held["RETAINED_SECONDS"] == Learned.RETAINED_SECONDS
    assert held["MANY_VALUES"] == Learned.MANY_VALUES
    assert held["MOST_BYTES"] == MOST_REFERENCE_BYTES
    assert held["MOST_WORD_BYTES"] == MOST_REFERENCE_WORD_BYTES


def test_a_name_is_read_as_text_or_as_its_bytes() -> None:
    assert is_reference("SERVER_TOKEN")
    assert is_reference(b"SERVER_TOKEN")
    assert not is_reference(b"\xff")
    assert not is_reference("SERVER_TÖKEN")
