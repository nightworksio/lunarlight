"""Where a JWT is in a text, told by its shape: read a character at a time, so
that a long run of what starts one is read once."""

from __future__ import annotations

from typing import Final

JWT: Final = (
    r"(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])"
    r"(?:[A-Za-z0-9]*[_-]){0,3}?"
    r"(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+"
    r"|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))"
)
"""A JWT, as a pattern Python, JavaScript, PCRE and Rust read alike: what may
stand before it, then the token itself as the first group. The redact
package takes it as its ``jwt`` shape, so a token is the same token to every
reader.

The header is a JSON object, which every JOSE library writes opening
``{"``, so it starts ``eyJ``, and names its algorithm, so it is fourteen
characters at the least. A signed token is the header, a payload that
starts ``eyJ`` too and a signature, which may be empty; an encrypted token
is the header and four parts, the first of which may be empty, and is tried
first. What stands before it is the start, a character base64url does not
write, or an escape, ``\\n``, ``\\r``, ``\\t``, JSON's ``\\u0022`` or a
percent-encoded byte. A name may be glued to it by ``_`` or ``-``: up to three
words, each closed by one of the two, from where its run of base64url
begins. It ends at its last part: a full stop after it is the sentence's."""

_OPENING: Final = "eyJ"
_SHORTEST_HEADER: Final = 14
_MOST_GLUED: Final = 3
"""The most words, each closed by ``_`` or ``-``, a token may be glued
behind: the ``{0,3}`` of :data:`JWT`."""
_BASE64URL: Final = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_")
_HEX: Final = frozenset("0123456789abcdefABCDEF")


def _run(text: str, at: int) -> int:
    """How many of the characters of ``text`` from ``at`` base64url writes."""
    end = at
    while end < len(text) and text[end] in _BASE64URL:
        end += 1
    return end - at


def _begins(text: str, at: int) -> bool:
    """Whether a token may begin at ``at``: at the start, after a character
    base64url does not write, after an escape whose last characters are its
    own, or behind a name glued to it."""
    if at == 0:
        return True
    before = text[at - 1]
    if before not in _BASE64URL:
        return True
    if before in "_-":
        return _glued(text, at)
    back = text[max(at - 6, 0) : at]
    escaped = before in "nrt" and back[-2:-1] == "\\"
    encoded = back[-3:-2] == "%" and all(character in _HEX for character in back[-2:])
    unicode = back[:2] == "\\u" and len(back) == 6 and all(character in _HEX for character in back[2:])
    return escaped or encoded or unicode


def _glued(text: str, at: int) -> bool:
    """Whether what is glued in front of a token at ``at``, back to where its
    run of base64url begins, is no more than three words, each closed by
    ``_`` or ``-``. It looks no further back than the word past them."""
    joints = 0
    at -= 1
    while at >= 0 and text[at] in _BASE64URL:
        if text[at] in "_-":
            joints += 1
            if joints > _MOST_GLUED:
                return False
        at -= 1
    return True


def _token(text: str, start: int) -> int | None:
    """Where the token that starts at ``start`` ends, where one does: a
    header and then the four parts of an encrypted token or the payload and
    signature of a signed one."""
    header = _run(text, start)
    if header < _SHORTEST_HEADER:
        return None
    at = start + header
    if text[at : at + 1] != ".":
        return None
    return _encrypted(text, at + 1) or _signed(text, at + 1)


def _encrypted(text: str, at: int) -> int | None:
    """Where an encrypted token's tag ends, from the encrypted key at ``at``,
    empty or not, then three parts that are not empty."""
    at += _run(text, at)
    for _ in range(3):
        if text[at : at + 1] != ".":
            return None
        run = _run(text, at + 1)
        if run == 0:
            return None
        at += 1 + run
    return at


def _signed(text: str, at: int) -> int | None:
    """Where a signed token's signature ends, from a payload at ``at`` that
    starts ``eyJ``, a dot and a signature, empty or not."""
    if not text.startswith(_OPENING, at):
        return None
    at += _run(text, at)
    if text[at : at + 1] != ".":
        return None
    return at + 1 + _run(text, at + 1)


def jwt_in(text: str, start: int) -> tuple[int, int] | None:
    """Where the first JWT in ``text`` at or after ``start`` is.

    Where a start that may begin one is no token, no later start in its run
    of base64url is either, as each reads to where the run ends: the run is
    passed over, and read once."""
    at = text.find(_OPENING, start)
    while at >= 0:
        if _begins(text, at):
            end = _token(text, at)
            if end is not None:
                return at, end
            at = text.find(_OPENING, at + _run(text, at))
        else:
            at = text.find(_OPENING, at + len(_OPENING))
    return None
