"""Where a JWT is in a text, told by its shape: read a character at a time, so
that a long run of what starts one is read once."""

from __future__ import annotations

import re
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

_MOST_GLUED: Final = 3
"""The most words, each closed by ``_`` or ``-``, a token may be glued
behind: the ``{0,3}`` of :data:`JWT`."""
_BASE64URL: Final = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_")

_OPENING: Final = re.compile("eyJ")
_RUN_ENDS: Final = re.compile("[^A-Za-z0-9_-]")
_ESCAPED: Final = re.compile(r"(?<=\\[nrt])|(?<=\\u[0-9A-Fa-f]{4})|(?<=%[0-9A-Fa-f]{2})")
"""Where an escape ends whose last characters are base64url's own."""
_TOKEN: Final = re.compile(
    r"eyJ[A-Za-z0-9_-]{11,}+\.(?:[A-Za-z0-9_-]*+\.[A-Za-z0-9_-]++\.[A-Za-z0-9_-]++\.[A-Za-z0-9_-]++"
    r"|eyJ[A-Za-z0-9_-]*+\.[A-Za-z0-9_-]*+)"
)
"""The token of :data:`JWT` from where it starts, each run of it read once:
none is given back, as what follows one is no character of it."""


def _begins(text: str, at: int) -> bool:
    """Whether a token may begin at ``at`` with no name glued to it: at the
    start, after a character base64url does not write, or after an escape."""
    return at == 0 or text[at - 1] not in _BASE64URL or _ESCAPED.match(text, at) is not None


def _glued(text: str, at: int) -> bool:
    """Whether a token at ``at`` is behind a name glued to it: what stands in
    front of it, back to where its run of base64url begins, is no more than
    three words, each closed by ``_`` or ``-``. It looks no further back than
    the word past them."""
    joints = 0
    for before in range(at - 1, -1, -1):
        if text[before] not in _BASE64URL:
            return True
        if text[before] in "_-":
            joints += 1
            if joints > _MOST_GLUED:
                return False
        elif not joints:
            # What stands against the token is a word that nothing closes.
            return False
    return True


def jwt_in(text: str, start: int) -> tuple[int, int] | None:
    """Where the first JWT in ``text`` at or after ``start`` is.

    Where a start that may begin one is no token, no later start in its run
    of base64url is either, as each reads to where the run ends: the run is
    passed over, and read once."""
    while (opening := _OPENING.search(text, start)) is not None:
        at = opening.start()
        if not _begins(text, at) and not _glued(text, at):
            start = opening.end()
            continue
        token = _TOKEN.match(text, at)
        if token is not None:
            return token.span()
        ends = _RUN_ENDS.search(text, at)
        if ends is None:
            return None
        start = ends.start()
    return None
