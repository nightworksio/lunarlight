"""Byte ranges, with the engine of the Rust crate ``lunarlight-http``,
reached through ``lunarlight-native``: a ``Range`` written and read, a
``Content-Range`` read, how a server answers a range, and what came back
held to what was asked.

These are the part of HTTP a client of a host's own is worth handing over
for: a player that seeks and a download that goes on where it stopped ask
for the bytes from where they stand, and one that takes a server's answer
for them without holding it to what was asked plays or writes the wrong
bytes at the right place.

A message is handed over as what these read of it, never whole: its
``Range`` or its ``Content-Range`` among its headers. Every other header is
left out here, as one may hold a credential.
"""

from __future__ import annotations

import json
from collections.abc import Iterable
from typing import Any, Final, NamedTuple

import lunarlight_native
from lunarlight_native import Failed, Failure, Fault, Refusal, _native

__all__ = [
    "MOST_RANGES",
    "VERSION",
    "ByteRange",
    "ContentRange",
    "Part",
    "PartError",
    "RangeAnswer",
    "RangeError",
    "RangeRead",
    "answer_range",
    "read_content_range",
    "read_range",
    "received_range",
    "write_range",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

MOST_RANGES: Final = 100
"""The most ranges one ``Range`` is read or written with."""

lunarlight_native.require("http", VERSION)


class ByteRange(NamedTuple):
    """A range of bytes a request asks for, each counted from 0: ``first``
    and ``last``, both among them; ``first`` alone, for every byte from it
    on; or ``suffix`` alone, for the last so many bytes."""

    first: int | None = None
    last: int | None = None
    suffix: int | None = None

    def __str__(self) -> str:
        """The range as a ``Range`` writes it: ``0-99``, ``100-`` or
        ``-500``."""
        if self.suffix is not None:
            return f"-{self.suffix}"
        return f"{self.first}-" if self.last is None else f"{self.first}-{self.last}"


class RangeRead(NamedTuple):
    """The ranges a ``Range`` asks for, in order, and the value as every
    language writes it."""

    ranges: list[ByteRange]
    written: str


class ContentRange(NamedTuple):
    """What a ``Content-Range`` says: the ``first`` and the ``last`` byte of
    the part, both ``None`` in a ``416``, which holds none; the length of
    the whole, ``complete``, where it is known; and the value as every
    language writes it."""

    first: int | None
    last: int | None
    complete: int | None
    written: str


class Part(NamedTuple):
    """The bytes a server answers of a whole: from ``first`` to ``last``,
    ``length`` of them."""

    first: int
    last: int
    length: int


class RangeAnswer(NamedTuple):
    """How a server answers a request: its ``status``, ``200``, ``206`` or
    ``416``; the ``Content-Range`` it is answered with, where it has one;
    and the part it answers, where it answers one."""

    status: int
    content_range: str | None
    part: Part | None


class RangeError(Refusal, ValueError):
    """A ``Range`` or a ``Content-Range`` that cannot be read, by the
    field's ``kind``: ``unit``, ``malformed``, ``number``, ``backwards``,
    ``too_many`` or ``beyond``, and the byte it is ``at``."""

    def __init__(self, kind: str, at: int, message: str) -> None:
        super().__init__(kind, message)
        self.at = at


class PartError(Refusal):
    """What came back is not what was asked for, by its ``kind``:
    ``partial``, ``whole``, ``unsatisfiable``, ``status``, ``content_range``
    or ``other_part``. None of its body is to be used as the part."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


def _unread(said: Failed) -> RangeError:
    return RangeError(said.kind, said.detail["at"], said.message)


def _refused(failure: Failure) -> RangeError | Fault | ValueError:
    """A field the engine cannot read as :class:`RangeError`; a request
    that could not be read, or a fault, as every package raises one."""
    return lunarlight_native.error(failure, {}, default=_unread)


def _number(digits: str | None) -> int | None:
    return None if digits is None else int(digits)


def _content(read: dict[str, Any]) -> ContentRange:
    return ContentRange(_number(read["first"]), _number(read["last"]), _number(read["complete"]), read["written"])


def write_range(ranges: Iterable[ByteRange]) -> str:
    """The value of a ``Range`` that asks for ``ranges``: ``bytes=0-99,
    200-``.

    :raises ValueError: where there are none or more than
        :data:`MOST_RANGES`, a range asks for no byte or ends before it
        starts, or a byte is no whole number of 64 bits.
    """
    written = [{name: str(value) for name, value in asked._asdict().items() if value is not None} for asked in ranges]
    try:
        return _native.http_write_range(json.dumps(written))
    except Failure as failure:
        raise _refused(failure) from None


def read_range(field: str) -> RangeRead:
    """The ranges the value ``field`` of a ``Range`` asks for.

    :raises RangeError: where it cannot be read.
    """
    try:
        read = json.loads(_native.http_read_range(field))
    except Failure as failure:
        raise _refused(failure) from None
    ranges = [ByteRange(_number(one["first"]), _number(one["last"]), _number(one["suffix"])) for one in read["ranges"]]
    return RangeRead(ranges, read["written"])


def read_content_range(field: str) -> ContentRange:
    """The value ``field`` of a ``Content-Range``, read.

    :raises RangeError: where it cannot be read.
    """
    try:
        return _content(json.loads(_native.http_read_content_range(field)))
    except Failure as failure:
        raise _refused(failure) from None


def _named(name: str, headers: Iterable[tuple[str, str]]) -> list[list[str]]:
    """The headers of ``headers`` named ``name``, in any case: the one the
    engine reads, and none that may hold a credential."""
    return [[given, value] for given, value in headers if given.lower() == name]


def answer_range(method: str, headers: Iterable[tuple[str, str]], length: int) -> RangeAnswer:
    """How a server answers a request of ``method`` and ``headers`` for a
    whole of ``length`` bytes: a range is answered for ``GET`` alone, and
    the whole otherwise, or where the ``Range`` cannot be read.

    :raises ValueError: where ``length`` is no whole number of 64 bits.
    """
    request = {"method": method, "headers": _named("range", headers), "length": str(length)}
    try:
        answered = json.loads(_native.http_answer_range(json.dumps(request)))
    except Failure as failure:
        raise _refused(failure) from None
    part = answered["part"]
    return RangeAnswer(
        answered["status"],
        answered["content_range"],
        None if part is None else Part(int(part["first"]), int(part["last"]), int(part["length"])),
    )


def _part(said: Failed) -> PartError:
    return PartError(said.kind, said.message)


def received_range(asked: ByteRange | None, status: int, headers: Iterable[tuple[str, str]]) -> ContentRange | None:
    """Holds an answer of ``status`` and ``headers`` to what was ``asked``:
    the part it is, or ``None`` for the whole, which is asked for by asking
    for no range.

    :raises PartError: where it is not what was asked for.
    :raises ValueError: where ``asked`` is no range a ``Range`` reads.
    """
    sent = None if asked is None else f"bytes={asked}"
    came = {"asked": sent, "status": status, "headers": _named("content-range", headers)}
    try:
        read = json.loads(_native.http_received_range(json.dumps(came)))
    except Failure as failure:
        raise lunarlight_native.error(failure, {}, default=_part) from None
    return None if read == "whole" else _content(read)
