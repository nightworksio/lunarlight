"""HLS playlists, with the engine of the Rust crate ``lunarlight-hls``,
reached through ``lunarlight-native``: one read within limits, every
address in it found and resolved, and the playlist written again with
addresses replaced and every other byte as it was.

The address a playlist was fetched from, which every relative address in it
is resolved against, is a text that may carry a credential, as a signed one
does: it is a :class:`~lunarlight.secret.SecretText`, or plain text, and
each secret in it is handed to the engine beside the request, never written
into it. The addresses a playlist is read as are its own words, resolved,
so a signed one is answered with its signature: log none of them.

A playlist the engine does not read raises :class:`HlsError`, whose
``kind`` every language shares, with the line it is about and the byte it
is at, and nothing of the playlist.
"""

from __future__ import annotations

import json
from collections.abc import Iterable
from typing import Any, Final, NamedTuple, cast

import lunarlight_native
from lunarlight.secret import Lent, SecretText
from lunarlight_native import Failed, Failure, Fault, Refusal, _native

__all__ = ["VERSION", "HlsError", "Limits", "Playlist", "every", "read", "rewrite", "rewrite_every", "value"]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("hls", VERSION)


class HlsError(Refusal, ValueError):
    """A playlist the engine does not read, or a rewrite it does not write,
    by the reader's ``kind``, such as ``not_a_playlist`` or
    ``bad_replacement``, with the ``line`` it is about and the byte it is
    ``at``, where it is about one. The message quotes nothing of the
    playlist."""

    def __init__(self, kind: str, line: int | None, at: int | None, message: str) -> None:
        super().__init__(kind, message)
        self.line = line
        self.at = at


def _refusal(said: Failed) -> HlsError:
    return HlsError(said.kind, said.detail.get("line"), said.detail.get("at"), said.message)


def _raised(failure: Failure) -> HlsError | Fault | ValueError:
    """A refusal of the reader's as :class:`HlsError`; a request that could
    not be read, or a fault, as every package raises one."""
    return lunarlight_native.error(failure, {}, default=_refusal)


class Limits(NamedTuple):
    """The limits a playlist is read within that are not the reader's own:
    its ``bytes``, its ``lines``, and the bytes its variables may expand it
    to, ``expanded``. One that is ``None`` is the reader's."""

    bytes: int | None = None
    lines: int | None = None
    expanded: int | None = None


class Playlist(NamedTuple):
    """A playlist read: its ``kind``, ``media`` or ``multivariant``; the
    digits of its ``EXT-X-VERSION``, or ``None``; each tag, ``{"line",
    "name", "value", "attributes"}``; each address, ``{"line", "role",
    "tag", "attribute", "written", "reference", "resolved"}``; each line
    that was skipped, ``{"line", "reason"}``; and each variable it defines,
    as ``[name, value]``."""

    kind: str
    version: str | None
    tags: list[dict[str, Any]]
    addresses: list[dict[str, Any]]
    skipped: list[dict[str, Any]]
    variables: list[list[str]]


def _written(text: str | SecretText, lent: Lent) -> str | list[dict[str, Any]]:
    """``text`` as the engine reads it: plain, or in pieces whose secrets
    are lent."""
    return text if isinstance(text, str) else lent.pieces(text)


def _options(
    address: str | SecretText | None,
    imported: Iterable[tuple[str, str]] | None,
    limits: Limits | None,
    lent: Lent,
) -> str:
    options: dict[str, Any] = {}
    if imported is not None:
        options["imported"] = [[name, value] for name, value in imported]
    if address is not None:
        options["address"] = _written(address, lent)
    if limits is not None:
        options["limits"] = {name: bound for name, bound in limits._asdict().items() if bound is not None}
    return json.dumps(options)


def read(
    data: bytes,
    address: str | SecretText | None = None,
    imported: Iterable[tuple[str, str]] | None = None,
    limits: Limits | None = None,
) -> Playlist:
    """The playlist ``data`` is, every relative address in it resolved
    against ``address``, where it was fetched from, with the variables
    ``imported`` from the multivariant playlist it was reached from: without
    them, an ``EXT-X-DEFINE:IMPORT`` is refused.

    :raises HlsError: where it is no playlist the engine reads.
    :raises ValueError: where a variable imported is none.
    """
    lent = Lent()
    options = _options(address, imported, limits, lent)
    try:
        # An address resolved against a signed one may hold its secret, so
        # the answer is a local of no frame, which a traceback would show.
        return Playlist(**json.loads(_native.hls_read(data, options, lent.expose())))
    except Failure as failure:
        raise _raised(failure) from None


def rewrite(
    data: bytes,
    replace: Iterable[str | SecretText | None],
    address: str | SecretText | None = None,
    imported: Iterable[tuple[str, str]] | None = None,
    limits: Limits | None = None,
) -> str:
    """The playlist ``data`` is, read as :func:`read` reads it, written again
    with every byte but its addresses as it was: ``replace`` has an entry for
    each address reading answers, in their order, ``None`` for one that is
    kept, and otherwise the new one.

    :raises HlsError: of kind ``bad_replacement`` where a new address would
        not read back as itself, and ``too_large`` where the text would be
        longer than what is read.
    :raises ValueError: where ``replace`` is not as long as the addresses
        are many.
    """
    lent = Lent()
    options = _options(address, imported, limits, lent)
    new = [None if one is None else _written(one, lent) for one in replace]
    try:
        return _native.hls_rewrite(data, options, json.dumps(new), lent.expose())
    except Failure as failure:
        raise _raised(failure) from None


def every(
    data: bytes,
    address: str | SecretText | None = None,
    imported: Iterable[tuple[str, str]] | None = None,
    limits: Limits | None = None,
) -> list[dict[str, Any]]:
    """Every address a player might find in ``data``, whether or not it is a
    playlist, each as :class:`Playlist` writes one: each line that is no tag
    and no comment, and each ``URI`` of a tag, known or not, in quotes or not.
    One that is the whole value of a tag names the tag and no attribute. It is
    for a proxy whose player takes what :func:`read` refuses.

    :raises HlsError: for what bounds the work, and where ``data`` is not
        UTF-8.
    :raises ValueError: where a variable imported is none.
    """
    lent = Lent()
    options = _options(address, imported, limits, lent)
    try:
        # A local of no frame, as what is read is not.
        return cast("list[dict[str, Any]]", json.loads(_native.hls_every(data, options, lent.expose())))
    except Failure as failure:
        raise _raised(failure) from None


def rewrite_every(
    data: bytes,
    replace: Iterable[str | SecretText | None],
    address: str | SecretText | None = None,
    imported: Iterable[tuple[str, str]] | None = None,
    limits: Limits | None = None,
) -> str:
    """The text ``data`` is, written again with every byte but the addresses
    :func:`every` answers as it was, ``replace`` with an entry for each, as
    :func:`rewrite` takes them.

    :raises HlsError: as :func:`every` and :func:`rewrite`.
    :raises ValueError: where ``replace`` is not as long as the addresses
        are many.
    """
    lent = Lent()
    options = _options(address, imported, limits, lent)
    new = [None if one is None else _written(one, lent) for one in replace]
    try:
        return _native.hls_rewrite_every(data, options, json.dumps(new), lent.expose())
    except Failure as failure:
        raise _raised(failure) from None


def value(written: str) -> dict[str, Any] | None:
    """The attribute's value ``written`` writes, by each type it reads as:
    ``{"quoted", "list", "enumerated", "integer", "hex", "hex_bytes",
    "float", "signed_float", "resolution"}``, each ``None`` where it is not
    of that type, or ``None`` where it is no attribute's value."""
    read: dict[str, Any] | None = json.loads(_native.hls_value(written))
    return read
