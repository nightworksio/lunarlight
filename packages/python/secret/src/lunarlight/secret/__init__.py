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

:class:`SecretHeader` is a header whose value may carry a credential, shown
as the crate ``lunarlight-http`` shows one: by its name, a credential's
value is withheld even where it was given as plain text, and a URL is shown
without its credentials, with the answers ``vectors/http/credential/``
holds.

A secret's value is a text or bytes, so a raw key that is no text is held
as it is: :meth:`Secret.expose` answers a text and
:meth:`Secret.expose_bytes` the bytes.

A secret says which hosts it may be sent to (:meth:`Secret.only_to`), as
a :class:`Bound`, and carries that with it: :meth:`Secret.misdirected`
answers why a request to another host, or in the clear, is not sent, as a
:class:`Misdirected`, and a :class:`BoundError` refuses an entry that is no
host by its place and its :class:`HostFault`, never by what it says.
:class:`Carried` is what a request keeps of a bound secret written into
bytes: its name and its hosts.

:class:`Lent` is how a package hands secrets to an engine: beside a
request, which names each by its place, so none is written into its JSON.

A secret's value stays in Python: what the package holds of it is small,
and crossing into a binding would cost more than the work. The hosts a
secret is bound to are no secret, and the engine reads them, since an
A-label is read with IDNA's tables.
"""

from __future__ import annotations

from typing import Final

import lunarlight_native
from lunarlight_native import instant

from ._bound import Bound, BoundError, Carried, HostFault, Misdirected, MisdirectedKind
from ._headers import SecretHeader
from ._jwt import JWT
from ._lent import Lent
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
    redaction,
    without_secrets,
)
from ._withheld import (
    KEY_LENGTH,
    Login,
    Withholder,
    excerpt,
    login,
    path_without_credentials,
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
    "Bound",
    "BoundError",
    "Carried",
    "HoldsSecret",
    "HostFault",
    "Lent",
    "Login",
    "Misdirected",
    "MisdirectedKind",
    "Secret",
    "SecretHeader",
    "SecretText",
    "Segment",
    "Withholder",
    "excerpt",
    "instant",
    "is_secret",
    "login",
    "path_without_credentials",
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

lunarlight_native.require("secret", VERSION)
