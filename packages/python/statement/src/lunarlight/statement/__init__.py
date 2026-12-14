"""Reading a bank's export, MT940, CAMT.053, CODA, a bank's CSV or PayPal's,
with the engine of the Rust crate ``lunarlight-statement``, reached through
``lunarlight-native``.

:func:`detect` tells the format of a file from its bytes, and :func:`read`
reads every statement of it, with the check of each: whether its opening
balance and its entries add up to its closing balance. A statement that
does not add up is read all the same, and the difference is part of the
answer. A file that cannot be read raises :class:`Unreadable`, whose kind
every language shares and whose message carries a line or a limit, never
the content of the file.

The year a file is read in is given, which settles a two-digit year: a
component reads no clock. The limits on a file's size, its lines and its
fields are the reader's own unless :class:`Options` names them.
"""

from __future__ import annotations

import json
from collections.abc import Mapping
from typing import Any, Final, NamedTuple, final

import lunarlight_native
from lunarlight_native import Failure, _native

__all__ = ["VERSION", "Options", "Read", "Unreadable", "detect", "format", "formats", "read"]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("statement", VERSION)


class Unreadable(Exception):
    """A file that cannot be read as the format it was read as, by the
    reader's ``kind``: ``malformed``, ``bad_amount``, ``too_many_lines`` and
    the others ``vectors/statement/`` names. The message names a line or a
    limit and never content of the file."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


def _raised(failure: Failure) -> Exception:
    """A reader's refusal as :class:`Unreadable`, by its kind; a request that
    could not be read, or a fault, as every package raises one."""
    said = lunarlight_native.failed(failure)
    if said.kind in ("request", "fault"):
        return lunarlight_native.error(failure, {})
    return Unreadable(said.kind, said.message)


def detect(data: bytes) -> str | None:
    """The format ``data`` is in, by its name, without reading the whole
    file, or ``None`` where it is in none."""
    return _native.statement_detect(data)


def formats() -> list[str]:
    """The name of every format, in the order :func:`detect` tries them."""
    names: list[str] = json.loads(_native.statement_formats())
    return names


def format(name: str) -> str:
    """The format ``name`` names, by the name it has in every language.

    :raises ValueError: for a format there is not, in the words the crate
        refuses it in.
    """
    try:
        return _native.statement_format(name)
    except Failure as failure:
        raise _raised(failure) from None


@final
class Options:
    """What a file is read with: the ``year`` it is read in, the ``limits``
    that are lowered or raised by their names, and the ``format`` it is read
    as, where it is not to be detected. They are checked when they are made.

    :raises ValueError: for a year no reader reads in, a limit that is no
        whole number of zero or more, or a limit or a format there is not,
        in the words the crate refuses them in.
    """

    __slots__ = ("_written",)

    def __init__(self, year: int, limits: Mapping[str, int] | None = None, format: str | None = None) -> None:
        written: dict[str, Any] = {"year": year}
        if limits is not None:
            written["limits"] = dict(limits)
        if format is not None:
            written["format"] = format
        text = json.dumps(written)
        try:
            _native.statement_check_options(text)
        except Failure as failure:
            raise _raised(failure) from None
        self._written = text

    def __repr__(self) -> str:
        return f"Options({self._written})"


class Read(NamedTuple):
    """Every statement of a file, as JSON reads it, and the check of each:
    ``"balanced"``, ``{"unchecked": why}`` or ``{"unbalanced": {"difference":
    {"minor", "currency"}}}``."""

    format: str
    statements: list[dict[str, Any]]
    checks: list[Any]


def read(data: bytes, options: Options) -> Read:
    """Every statement of ``data``, read as the format ``options`` names or
    as the one it is detected to be.

    :raises Unreadable: where the file cannot be read.
    """
    try:
        answered = json.loads(_native.statement_read(data, options._written))
    except Failure as failure:
        raise _raised(failure) from None
    return Read(answered["format"], answered["statements"], answered["checks"])
