"""Every vector of ``vectors/locale/``, answered through this package as the
bridge's own runner answers it. An input asks one thing of each of a list
of texts, and the answer is under each text."""

from __future__ import annotations

import base64
from collections.abc import Callable
from typing import Any

from lunarlight.locale import (
    AcceptLanguage,
    Range,
    Tag,
    TagError,
    fallbacks,
    filter,
    is_iso_639_1,
    lookup,
    shortened,
)
from lunarlight_testing import answer_every, read, texts, vector


def listed(text: str) -> list[str]:
    """The texts of a list such as ``nl-BE, en``."""
    return text.split(", ")


def tags(given: list[str]) -> list[Tag]:
    return [Tag.parse(text) for text in given]


def range_refused(data: bytes) -> str | None:
    """The kind ``data`` is refused by as a range, or nothing where it is read."""
    try:
        Range.parse(data)
    except TagError as refused:
        return refused.kind
    return None


def parse(data: bytes) -> Any:
    try:
        tag = Tag.parse(data)
    except TagError as refused:
        # A range is refused for its length and its bytes as a tag is.
        kind = refused.kind
        if kind in ("too_long", "not_utf8") and range_refused(data) != kind:
            raise AssertionError(f"the range is not refused as {kind}") from refused
        raise
    return tag.parts()


def canonical(text: str) -> Any:
    made = Tag.parse(text).canonical()
    assert made.canonical() == made
    return made.text


def accepted(accept: AcceptLanguage, available: list[str]) -> Any:
    chosen = accept.lookup(tags(available))
    return {
        "ranges": [one.text for one in accept.ranges],
        "refused": [one.text for one in accept.refused],
        "lookup": None if chosen is None else chosen.text,
    }


def written(spelling: str, tag: Tag) -> Any:
    return {"tag": tag.text, "written": tag.spelled(spelling)}


def spelled(data: bytes) -> Any:
    tag, spelling = Tag.read_any_spelled(data)
    return {"tag": tag.text, "spelling": str(spelling), "written": tag.spelled(spelling)}


def write(spelling: str, text: str) -> Any:
    tag = Tag.parse(text)
    made = tag.spelled(spelling)
    assert Tag.read_spelled(spelling, made) == tag
    return made


def either(make: Callable[[], Tag]) -> Any:
    try:
        return make().text
    except TagError as refused:
        return {"error": refused.kind}


def likely(text: str) -> Any:
    tag = Tag.parse(text)
    most, least = either(tag.maximize), either(tag.minimize)
    if isinstance(most, str) and isinstance(least, str):
        assert Tag.parse(least).maximize().text == most, text
        assert Tag.parse(most).minimize().text == least, text
    return {"maximize": most, "minimize": least}


def marks(language: Tag, text: str) -> dict[str, Any]:
    """The words of address in ``text``, each of which is where its bytes
    say: the text there is the word, in any case unless it is exact."""
    found = language.address_marks(text)
    words = language.addressing()
    exact = {word["word"] for kind in ("formal", "informal") for word in words.get(kind, []) if word["exact"]}
    for mark in found.get("marks", []):
        written = text.encode()[mark["start"] : mark["end"]].decode()
        assert written == mark["word"] or (mark["word"] not in exact and written.lower() == mark["word"]), mark
    return found


def each(given: Any, answer: Callable[[str], Any]) -> dict[str, Any]:
    """What ``answer`` gives for each of the texts, under the text."""
    held = texts(given)
    assert held is not None
    answers = {}
    for text in held:
        try:
            answers[text] = answer(text)
        except TagError as refused:
            answers[text] = {"error": refused.kind}
    return answers


def answer(given: dict[str, Any]) -> Any:
    available = texts(given.get("available"))
    assert available is not None
    spelling = given.get("spelling") or ""
    sides = ("available", "spelling", "base64", "language")
    ((asked, held),) = [(key, value) for key, value in given.items() if key not in sides]
    if given.get("base64") is True:

        def raw(text: str) -> bytes:
            return base64.b64decode(text, validate=True)

        if asked == "parse":
            return each(held, lambda text: parse(raw(text)))
        if asked == "accept":
            return each(held, lambda text: accepted(AcceptLanguage(raw(text)), available))
        if asked == "read":
            return each(held, lambda text: written(spelling, Tag.read_spelled(spelling, raw(text))))
        if asked == "spelled":
            return each(held, lambda text: spelled(raw(text)))
        raise AssertionError(f"{asked} is not asked of bytes")

    def validated(text: str) -> bool:
        Tag.parse(text).validate()
        return True

    def filtered(text: str) -> list[str]:
        ranges = [Range.parse(one) for one in listed(text)]
        return [tag.text for tag in filter(ranges, tags(available))]

    def looked_up(text: str) -> str | None:
        ranges = [Range.parse(one) for one in listed(text)]
        chosen = lookup(ranges, tags(available))
        return None if chosen is None else chosen.text

    def named(text: str) -> str | None:
        found = Tag.named(text)
        return None if found is None else found.text

    asks: dict[str, Callable[[str], Any]] = {
        "parse": lambda text: parse(text.encode()),
        "canonical": canonical,
        "validate": validated,
        "fallbacks": lambda text: [tag.text for tag in fallbacks(tags(listed(text)))],
        "filter": filtered,
        "lookup": looked_up,
        "accept": lambda text: accepted(AcceptLanguage(text), available),
        "read": lambda text: written(spelling, Tag.read_spelled(spelling, text)),
        "write": lambda text: write(spelling, text),
        "spelled": lambda text: spelled(text.encode()),
        "likely": likely,
        "shortened": shortened,
        "names": lambda text: {"english": Tag.parse(text).english_name, "own": Tag.parse(text).own_name},
        "named": named,
        "direction": lambda text: str(Tag.parse(text).direction),
        "iso_639_1": is_iso_639_1,
        "address_words": lambda text: Tag.parse(text).addressing(),
        "address_marks": lambda text: marks(Tag.parse(given["language"]), text),
    }
    if asked not in asks:
        raise AssertionError(f"{asked} is nothing to ask")
    return each(held, asks[asked])


def test_every_vector_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, written_text = case_text
        given, expected = vector(written_text, "locale", case)
        return expected, {"ok": answer(given)}

    assert answer_every(((case, (case, text)) for case, text in read("locale")), one) > 0
