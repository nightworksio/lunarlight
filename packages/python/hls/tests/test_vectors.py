"""Every vector of ``vectors/hls/``, answered through this package as the
bridge's own runner answers it: the address a playlist was fetched from
lent as a secret whole, and every rewrite read back."""

from __future__ import annotations

import base64
from typing import Any

from lunarlight.hls import HlsError, Limits, Playlist, every, read, rewrite, rewrite_every, value
from lunarlight.secret import Secret, SecretText
from lunarlight_testing import answer_every, files, vector


def playlist(given: dict[str, Any]) -> bytes:
    """The bytes of the playlist of ``given``."""
    text = given.get("playlist")
    return text.encode() if text is not None else base64.b64decode(given["playlist_base64"])


def options(given: dict[str, Any]) -> dict[str, Any]:
    """What ``given`` is read with, its address a secret whole."""
    named: dict[str, Any] = {}
    if "address" in given:
        named["address"] = SecretText([Secret(given["address"])])
    if "imported" in given:
        named["imported"] = [(name, written) for name, written in given["imported"]]
    if "limits" in given:
        named["limits"] = Limits(**given["limits"])
    return named


def rewritten(case: str, given: dict[str, Any]) -> str:
    """``given`` rewritten, each address its ``replace`` names replaced, and
    read back: every address is where it was, and is the one it was
    replaced with."""
    data = playlist(given)
    before = read(data, **options(given)).addresses
    replace = [given["replace"].get(address["reference"]) for address in before]
    written = rewrite(data, replace, **options(given))
    after = read(written.encode(), **options(given)).addresses
    assert len(after) == len(before), case
    for was, new, now in zip(before, replace, after, strict=True):
        assert now["written"] == (was["written"] if new is None else new), case
        assert now["role"] == was["role"], case
    return written


def replaced(given: dict[str, Any]) -> dict[str, Any]:
    """Every address of ``given``, and its text with each its ``replace``
    names replaced."""
    data = playlist(given)
    addresses = every(data, **options(given))
    replace = [given["replace"].get(address["reference"]) for address in addresses]
    return {"addresses": addresses, "written": rewrite_every(data, replace, **options(given))}


def shown(found: Playlist) -> dict[str, Any]:
    """A playlist as a vector writes it."""
    return found._asdict()


def answer(case: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, in the shape of its
    ``expect``."""
    kind = case.split("/")[0]
    if kind == "value":
        return {"ok": value(given["value"])}
    try:
        if kind == "read":
            return {"ok": shown(read(playlist(given), **options(given)))}
        if kind == "every":
            return {"ok": replaced(given)}
        assert kind == "rewrite", f"{case}: no such kind of case"
        return {"ok": rewritten(case, given)}
    except HlsError as refused:
        return {"error": refused.kind}


def test_every_vector_is_answered_as_it_expects() -> None:
    held = dict(files("hls"))
    cases = [name.removesuffix(".json") for name in held if name.endswith(".json")]

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(held[f"{case}.json"].decode(), "hls", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 0
