"""Language tags (RFC 5646), the ranges someone asks for (RFC 4647),
``Accept-Language`` (RFC 9110), and how systems spell a language their own
way, with the engine of the Rust crate ``lunarlight-locale``, reached
through ``lunarlight-native``.

A :class:`Tag` and a :class:`Range` are read from their text or their
bytes, as a header or a file hands them over: their length first, and then
that they are UTF-8. A refusal is a :class:`TagError` of the engine's kind,
with the part of the tag it is refused for where it names one. A choice
among the available tags, :func:`lookup`, :func:`filter` and
:meth:`AcceptLanguage.lookup`, answers with the very objects it was
handed.

:meth:`Tag.addressing` is the words a language addresses its reader with,
formally and informally, and :meth:`Tag.address_marks` those a text has.
"""

from __future__ import annotations

import json
from collections.abc import Iterable, Sequence
from enum import StrEnum
from typing import Any, Final, final

import lunarlight_native
from lunarlight_native import Failed, Refusal, Refusing, shown
from lunarlight_native import _native as native

__all__ = [
    "VERSION",
    "AcceptLanguage",
    "Direction",
    "Range",
    "Spelling",
    "Tag",
    "TagError",
    "fallbacks",
    "filter",
    "is_iso_639_1",
    "lookup",
    "shortened",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("locale", VERSION)


class TagError(Refusal, ValueError):
    """Why a text is no tag or no range, or a tag cannot be said, by the
    engine's ``kind``: ``too_long``, ``not_utf8``, ``malformed``,
    ``repeated``, ``unregistered``, ``no_likely_subtags`` or
    ``unspellable``. ``subtag`` is the part it is refused for, where it
    names one, and empty otherwise."""

    def __init__(self, kind: str, message: str, subtag: str = "") -> None:
        super().__init__(kind, message)
        self.subtag = subtag


def _refused(said: Failed) -> TagError:
    return TagError(said.kind, said.message, str(said.detail.get("subtag", "")))


_refusing: Final = Refusing({}, default=_refused)


def _bytes(text: str | bytes) -> bytes:
    return text.encode() if isinstance(text, str) else bytes(text)


class Direction(StrEnum):
    """Which way a language is written."""

    LTR = "ltr"
    RTL = "rtl"


class Spelling(StrEnum):
    """A system that spells a language its own way: ``nl_BE.UTF-8`` (POSIX),
    ``b+nl+BE`` and ``nl-rBE`` (Android), ``nl_BE`` and the tag itself."""

    POSIX = "posix"
    ANDROID = "android"
    UNDERSCORED = "underscored"
    BCP47 = "bcp47"


@final
class Tag:
    """A well-formed language tag, such as ``nl-BE`` or ``zh-Hant-TW``,
    written in the case RFC 5646 writes each part in. Two tags are equal
    where they are written alike."""

    __slots__ = ("_native", "_text")

    _native: native.Tag
    _text: str

    def __init__(self) -> None:
        raise TypeError("a Tag is read with Tag.parse")

    @classmethod
    def _of(cls, held: native.Tag) -> Tag:
        tag = cls.__new__(cls)
        tag._native = held
        tag._text = held.text()
        return tag

    @classmethod
    def parse(cls, text: str | bytes) -> Tag:
        """The tag ``text`` writes.

        :raises TagError: ``too_long``, ``not_utf8``, ``malformed`` or
            ``repeated``.
        """
        with _refusing:
            return cls._of(native.Tag.parse(_bytes(text)))

    @classmethod
    def named(cls, name: str | bytes) -> Tag | None:
        """The language ``name`` is the English or the own name of, matched
        without case or accents, or ``None``."""
        found = native.Tag.named(_bytes(name))
        return None if found is None else cls._of(found)

    @classmethod
    def read_spelled(cls, spelling: Spelling | str, text: str | bytes) -> Tag:
        """The language ``text`` spells in the system ``spelling``."""
        with _refusing:
            return cls._of(native.locale_read_spelled(str(spelling), _bytes(text)))

    @classmethod
    def read_any_spelled(cls, text: str | bytes) -> tuple[Tag, Spelling]:
        """The language ``text`` spells in whichever system wrote it, and that
        system, told from the marks only it makes."""
        with _refusing:
            tag, spelling = native.locale_read_any_spelled(_bytes(text))
        return cls._of(tag), Spelling(spelling)

    @property
    def text(self) -> str:
        """The tag, as it is written."""
        return self._text

    def __str__(self) -> str:
        return self._text

    @shown
    def __repr__(self) -> str:
        return f"Tag({self._text!r})"

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Tag) and other._text == self._text

    def __hash__(self) -> int:
        return hash(self._text)

    def parts(self) -> dict[str, Any]:
        """Its parts: ``tag``, the whole, and ``language``, ``extlang``,
        ``script``, ``region``, ``variants`` (a list), ``extensions`` and
        ``private_use`` where it has them."""
        with _refusing:
            parts: dict[str, Any] = json.loads(self._native.parts())
        return parts

    def canonical(self) -> Tag:
        """The one form of the tags that mean the same (RFC 5646, 4.5)."""
        with _refusing:
            return Tag._of(self._native.canonical())

    def validate(self) -> None:
        """Asks the IANA registry whether each subtag exists.

        :raises TagError: ``unregistered``, with the first subtag that does
            not exist.
        """
        with _refusing:
            self._native.validate()

    def maximize(self) -> Tag:
        """The tag with the script and region it leaves out, as CLDR finds
        them likely.

        :raises TagError: ``no_likely_subtags`` for a language CLDR knows
            nothing of.
        """
        with _refusing:
            return Tag._of(self._native.maximize())

    def minimize(self) -> Tag:
        """The shortest tag that :meth:`maximize` gives the same tag for."""
        with _refusing:
            return Tag._of(self._native.minimize())

    @property
    def english_name(self) -> str | None:
        """What CLDR calls the language in English."""
        with _refusing:
            return self._native.english_name()

    @property
    def own_name(self) -> str | None:
        """What CLDR calls the language in that language."""
        with _refusing:
            return self._native.own_name()

    @property
    def direction(self) -> Direction:
        """Which way the language is written."""
        with _refusing:
            return Direction(self._native.direction())

    def addressing(self) -> dict[str, Any]:
        """What is known of how the language addresses its reader.

        ``addressing`` is ``words``, ``one_way`` or ``unknown``, and with
        ``words`` the lists ``formal`` and ``informal`` hold its words,
        each with its ``word``, and whether it is ``exact``, ``ambiguous``
        and ``ambiguous_at_start``. ``unknown`` says no list is held, and
        nothing of the language: Swedish is unknown, and English, which
        says ``you`` to everyone, is ``one_way``.
        """
        with _refusing:
            known: dict[str, Any] = json.loads(self._native.addressing())
        return known

    def address_marks(self, text: str) -> dict[str, Any]:
        """The words of ``text`` that address its reader.

        ``addressing`` is as :meth:`addressing` answers it, and with
        ``words`` the list ``marks`` holds each word found, in the order of
        the text: its ``address``, ``formal`` or ``informal``, the ``word``
        as the engine holds it, whether it is ``ambiguous`` here, and its
        ``start`` and ``end``.

        Those count bytes of the text's UTF-8, as in every language, and
        not characters: the word is ``text.encode()[start:end].decode()``.
        The text is read as it is, so compose it (NFC) first.
        """
        with _refusing:
            found: dict[str, Any] = json.loads(self._native.address_marks(text))
        return found

    def spelled(self, spelling: Spelling | str) -> str:
        """The tag as the system ``spelling`` spells it.

        :raises TagError: ``unspellable``, with the part that cannot be said.
        """
        with _refusing:
            return native.locale_write_spelled(str(spelling), self._native)


@final
class Range:
    """What someone asks for: a language tag, or a pattern of one, such as
    ``de-*-DE``."""

    __slots__ = ("_native", "_text")

    _native: native.Range
    _text: str

    def __init__(self) -> None:
        raise TypeError("a Range is read with Range.parse")

    @classmethod
    def _of(cls, held: native.Range) -> Range:
        made = cls.__new__(cls)
        made._native = held
        made._text = held.text()
        return made

    @classmethod
    def parse(cls, text: str | bytes) -> Range:
        """The range ``text`` writes.

        :raises TagError: as a tag is refused.
        """
        with _refusing:
            return cls._of(native.Range.parse(_bytes(text)))

    @classmethod
    def of(cls, tag: Tag) -> Range:
        """The range that asks for ``tag`` and what is more specific."""
        return cls._of(native.Range.of(tag._native))

    @property
    def text(self) -> str:
        """The range, as it is written."""
        return self._text

    def __str__(self) -> str:
        return self._text

    @shown
    def __repr__(self) -> str:
        return f"Range({self._text!r})"

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Range) and other._text == self._text

    def __hash__(self) -> int:
        return hash(self._text)

    def matches(self, tag: Tag) -> bool:
        """Whether the range matches ``tag``, by extended filtering (RFC
        4647, 3.3.2)."""
        with _refusing:
            return self._native.matches(tag._native)


def _texts(items: Iterable[Tag | Range]) -> str:
    return json.dumps([item.text for item in items])


def _chosen(position: str, available: Sequence[Tag]) -> Tag | None:
    at = json.loads(position)
    return None if at is None else available[at]


@final
class AcceptLanguage:
    """What an ``Accept-Language`` header asks for. It is never refused: an
    entry that cannot be read, and every entry past the first 32, is passed
    over."""

    __slots__ = ("_native",)

    _native: native.AcceptLanguage

    def __init__(self, header: str | bytes) -> None:
        self._native = native.AcceptLanguage.read(_bytes(header))

    @property
    def ranges(self) -> list[Range]:
        """The ranges that are asked for, the most wanted first."""
        with _refusing:
            return [Range.parse(text) for text in json.loads(self._native.ranges())]

    @property
    def refused(self) -> list[Range]:
        """The ranges that are not acceptable, which have a weight of zero."""
        with _refusing:
            return [Range.parse(text) for text in json.loads(self._native.refused())]

    def lookup(self, available: Sequence[Tag]) -> Tag | None:
        """The one tag of ``available`` that is best, among those that are
        not refused, or ``None``."""
        with _refusing:
            return _chosen(self._native.lookup(_texts(available)), available)


def is_iso_639_1(code: str | bytes) -> bool:
    """Whether ``code`` is a code of ISO 639-1, in any case."""
    return native.locale_is_iso_639_1(_bytes(code))


def shortened(text: str) -> list[str]:
    """``text``, and what is left of it each time a subtag is dropped from
    its end, longest first. The text need not be a tag, and is never
    refused."""
    with _refusing:
        texts: list[str] = json.loads(native.locale_shortened(text))
    return texts


def filter(ranges: Iterable[Range], available: Sequence[Tag]) -> list[Tag]:
    """The tags of ``available`` that any of ``ranges`` matches, in the
    order of the ranges (RFC 4647, 3.3.2)."""
    with _refusing:
        positions: list[int] = json.loads(native.locale_filter(_texts(ranges), _texts(available)))
    return [available[at] for at in positions]


def lookup(ranges: Iterable[Range], available: Sequence[Tag]) -> Tag | None:
    """The one tag of ``available`` that is best for someone who asks for
    ``ranges``, their first choice first (RFC 4647, 3.4), or ``None``."""
    with _refusing:
        return _chosen(native.locale_lookup(_texts(ranges), _texts(available)), available)


def fallbacks(tags: Iterable[Tag]) -> list[Tag]:
    """The tags to look for, most specific first, for someone who asks for
    ``tags``."""
    with _refusing:
        return [Tag.parse(text) for text in json.loads(native.locale_fallbacks(_texts(tags)))]
