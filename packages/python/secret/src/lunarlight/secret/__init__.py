"""A secret's value, which nothing prints, and the rules that keep a
credential out of what an operator is shown.

A :class:`Secret` and a :class:`SecretText` show their redaction wherever
Python would show a value, ``[REDACTED]`` or ``[REDACTED:NAME]``: their
``repr``, their ``str``, ``format`` and an f-string, and so a log line, a
traceback's locals and ``pprint``. They refuse to be pickled, and are not
JSON; the value leaves only through a method whose name starts with
``expose``, so every place it does is found by that name. A secret issued
for a time carries when it expires, which is no secret, and
:meth:`Secret.expired_at` says whether it has passed at an instant the
caller's clock told. :func:`redaction` writes what a secret of a name
shows, and :data:`REDACTED_PREFIX` is what every redaction opens with.
:func:`instant` is the one check that a moment is an instant, an offset
from UTC named, which every package that is handed a moment asks. A
class that is made from a secret, such as a key read from one, extends
:class:`HoldsSecret` and is shown the same way, as is the :class:`Login`
that :func:`login` finds in a URL.

:func:`is_secret` is the one rule for a setting's name that holds a
credential, and :class:`Withholder` with :func:`withheld` and the functions
beside it take credentials out of another service's words before an
operator is shown them, as the Rust crate ``lunarlight-secret`` does, with
the answers ``vectors/secret/`` holds.

The package is Python alone: what it holds is small, and crossing into a
binding would cost more than the work.
"""

from __future__ import annotations

from typing import Final

from ._names import ACCOUNT_WORDS, CREDENTIAL_WORDS, SECRET_HEADERS, WHOLE_WORDS, is_secret, plain_name
from ._secret import (
    NAMED,
    REDACTED,
    REDACTED_PREFIX,
    STAND_IN,
    HoldsSecret,
    Secret,
    SecretText,
    Segment,
    instant,
    redaction,
    without_secrets,
)
from ._withheld import (
    JWT,
    KEY_LENGTH,
    Login,
    Withholder,
    excerpt,
    login,
    withheld,
    withheld_by,
    withheld_text,
    without_credentials,
    without_query,
)

__all__ = [
    "ACCOUNT_WORDS",
    "CREDENTIAL_WORDS",
    "JWT",
    "KEY_LENGTH",
    "NAMED",
    "REDACTED",
    "REDACTED_PREFIX",
    "SECRET_HEADERS",
    "STAND_IN",
    "VERSION",
    "WHOLE_WORDS",
    "HoldsSecret",
    "Login",
    "Secret",
    "SecretText",
    "Segment",
    "Withholder",
    "excerpt",
    "instant",
    "is_secret",
    "login",
    "plain_name",
    "redaction",
    "withheld",
    "withheld_by",
    "withheld_text",
    "without_credentials",
    "without_query",
    "without_secrets",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""
