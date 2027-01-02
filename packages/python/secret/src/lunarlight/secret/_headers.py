"""A header whose value may carry a credential, and how it is shown: as the
crate ``lunarlight-http`` shows one, with the answers
``vectors/http/credential/`` holds.

A caller may give an ``Authorization`` as plain text, and by its header's
name it is known for a credential. What says how it is sent, such as
``Bearer``, stays. The lists are the crate's, as its ``tables.json`` writes
them under ``WITHHELD``, which a test holds them to.
"""

from __future__ import annotations

import re
from collections.abc import Iterable
from itertools import takewhile
from typing import Final, NoReturn, final
from urllib.parse import unquote_to_bytes

from ._names import is_a_key_name, names_a_key, upper
from ._secret import NAMED, REDACTED, Secret, SecretText, _Redacted
from ._unicode import WHITE, trimmed
from ._withheld import path_without_credentials, url_without_credentials

HEADERS: Final = (
    "api-key",
    "apikey",
    "authorization",
    "cookie",
    "private-token",
    "proxy-authorization",
    "set-cookie",
    "x-access-token",
    "x-amz-security-token",
    "x-api-key",
    "x-auth-token",
    "x-goog-api-key",
    "x-vault-token",
)
"""The headers whose value is a credential."""

NAMED_HEADERS: Final = ("openticket-identifier",)
"""The headers that carry a credential, which no word of their name says."""

WORDS: Final = (
    "assertion",
    "auth",
    "cookie",
    "csrf",
    "jwt",
    "mfa",
    "otp",
    "phpsessid",
    "session",
    "sessionid",
    "sid",
    "signature",
    "ticket",
    "totp",
    "xsrf",
)
"""Words of a header's name that say its value is a credential, beside those
that name one anywhere, ``token`` and ``key`` among them. A number at the end
of a word is none of it."""

OPEN_WORDS: Final = (
    "algorithm",
    "allow",
    "count",
    "expires",
    "limit",
    "ratelimit",
    "remaining",
    "reset",
    "status",
    "timestamp",
    "type",
    "used",
)
"""Last words of a header's name that say its value is a number, a time or a
choice about the credential named in front of them, as in
``X-Token-Expires``. In front of its name they say nothing, as the value of
``X-Reset-Token`` is a token, and nor do they in front of another word: that
of ``X-Token-Reset-Code`` is a code."""

OPEN_ENDS: Final = ("after", "at", "in", "on")
"""What may stand behind one of :data:`OPEN_WORDS` and say no more than it,
as in ``X-Token-Expires-At``."""

OPEN_KEYS: Final = (
    "accept-signature",
    "access-control-allow-credentials",
    "auth0",
    "cache-key",
    "completion-tokens",
    "idempotency-key",
    "input-tokens",
    "key-id",
    "max-tokens",
    "output-tokens",
    "prompt-tokens",
    "public-key",
    "sec-web-socket-key",
    "sec-websocket-key",
    "signature-input",
    "sort-key",
    "surrogate-key",
    "total-tokens",
)
"""What opens nothing though a word of it names a credential, as a header's
name writes it, by its whole words: the name of a request, of what a cache
holds, of a key and of a handshake's nonce, a key that is published or
sorted by, how many tokens a model reads and writes, what a signature
covers, a vendor, and the choice about credentials of a request across
origins."""

ADDRESSES: Final = ("azure-asyncoperation", "destination", "origin", "referer", "sourcemap")
"""The headers whose value is a URL, beside those the last word tells."""

ADDRESS_LAST_WORDS: Final = ("location", "path", "redirect", "uri", "url")
"""The last word of a header's name that says its value is a URL or a path,
as ``X-Original-URL`` does."""

SCHEMES: Final = (
    "ApiKey",
    "AWS",
    "AWS4-HMAC-SHA256",
    "Basic",
    "Bearer",
    "Bot",
    "Concealed",
    "Digest",
    "DPoP",
    "GenieKey",
    "GNAP",
    "GoogleLogin",
    "Hawk",
    "HMAC",
    "HOBA",
    "Key",
    "Klaviyo-API-Key",
    "MAC",
    "Mutual",
    "Negotiate",
    "NTLM",
    "OAuth",
    "PrivateToken",
    "SCRAM-SHA-1",
    "SCRAM-SHA-256",
    "SharedAccessSignature",
    "SharedKey",
    "SharedKeyLite",
    "Signature",
    "Splunk",
    "SSWS",
    "Token",
    "vapid",
    "Zoho-oauthtoken",
)
"""The schemes an ``Authorization`` is written in. What stands first in one
of another scheme may be the credential itself, so nothing of it is shown."""

PROTOCOL_NAMES: Final = ("auth", "authorization", "jwt", "session", "ticket")
"""What a sub-protocol announces a credential by, beside a credential's
name."""

LONGEST_MARKER_NAME: Final = 128
"""The longest name a marker has, in characters: what follows the front of
one and does not end within them is text."""

_ASCII_LOWER: Final = str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz")
_DIGITS: Final = frozenset("0123456789")
_WRITTEN_SCHEMES: Final = frozenset(map(upper, SCHEMES))

_BEHIND_A_SMALL: Final = re.compile(r"(?<=[a-z0-9])(?=[A-Z])")
"""Where a capital begins a word: behind a small letter or a digit."""

_BEHIND_CAPITALS: Final = re.compile(r"(?<=[A-Z]{2})(?=[A-Z][a-z])")
"""Where one does behind two capitals: a small letter follows it."""

_RATE: Final = re.compile("rate-?limit")
_SCHEMED: Final = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*://")
_NOT_A_WORD: Final = re.compile("[^a-z0-9]+")

_AROUND_A_URL: Final = "\"'<>"
"""What parts a URL from what is around it in a text, beside white space."""

_MARKER: Final = re.compile(
    f"{re.escape(REDACTED)}|{re.escape(NAMED)}[^]{re.escape(''.join(sorted(WHITE)))}]{{1,{LONGEST_MARKER_NAME}}}]"
)
"""What a secret is shown as, named or not."""

_REFRESH: Final = re.compile(
    r"[\t\n\f\r ]*[0-9.]+(?:[\t\n\f\r ]*[;,][\t\n\f\r ]*|[\t\n\f\r ]+)"
    r"(?:[Uu][Rr][Ll][\t\n\f\r ]*=[\t\n\f\r ]*)?"
)
"""What stands in front of the URL of a ``Refresh``, whose white space is
ASCII's, as the HTML standard has it."""

_NO_ESCAPE: Final = re.compile("%(?![0-9A-Fa-f]{2})")

_BLANK: Final = re.compile(r"[ \t]+")
"""The white space of a header's grammar."""
_BETWEEN_LINKS: Final = re.compile(r"[ \t,]+")
_TARGET: Final = re.compile("[^>]+")
_PARAMETER_NAME: Final = re.compile(r"[A-Za-z0-9!#$%&'*+.^_`|~-]+")
"""A token of RFC 9110."""
_UNQUOTED: Final = re.compile(r'[^ \t;,"]+')
_QUOTED: Final = re.compile(r'((?:[^"\\]|\\.)*+)"', re.DOTALL)
"""A text up to the quote that closes it, the first that no backslash stands
in front of, and that quote."""
_END: Final = re.compile(r"\Z")
_LINK_ENDS: Final = re.compile(r"\Z|,")
_PARAMETER_ENDS: Final = re.compile(r"\Z|[;,]")

_SIGN: Final = re.compile("([.:=_-])")
"""What parts the words of a sub-protocol."""
_PART: Final = re.compile("[^.:=]+")
_WORD: Final = re.compile("[^_-]+")
_JOINT: Final = re.compile("[_-]")


def _lower(text: str) -> str:
    """``text`` with its ASCII letters in lower case, and every other
    character as it is."""
    return text.translate(_ASCII_LOWER)


def _spelled(name: str) -> str:
    """``name`` as the lists write one: in lower case, and with ``-`` for
    ``_``."""
    return _lower(trimmed(name)).replace("_", "-")


def _cuts(name: str) -> tuple[list[str], list[str]]:
    """The words of a header's name as the lists write them, cut where a
    capital begins a word too, in the two ways one does. ``X-SessionId`` is
    ``x-session-id`` in both, for a capital behind a small letter. For one
    behind two others, ``X-OTPCode`` is ``x-otp-code`` in the second alone,
    and ``X-JWTs`` is ``x-jwts`` in the first alone: a header is withheld
    where either says so. Behind one capital none begins a word, so
    ``X-OAuth-Scopes`` holds no ``auth``."""
    first = _BEHIND_A_SMALL.sub("-", name)
    second = _BEHIND_CAPITALS.sub("-", first)
    return _spelled(first).split("-"), _spelled(second).split("-")


def _is_address(name: str) -> bool:
    """Whether the value of the header ``name`` is a URL."""
    return _spelled(name) in ADDRESSES or any(words[-1] in ADDRESS_LAST_WORDS for words in _cuts(name))


def _names_authorization(words: list[str]) -> bool:
    return "authorization" in words or "authorizations" in words


def _authorizes(name: str) -> bool:
    """Whether the header ``name`` is an ``Authorization``, whoever hands it
    on."""
    return any(_names_authorization(words) for words in _cuts(name))


def withholds(name: str) -> bool:
    """Whether what shows the header ``name`` withholds its value: it is one
    of the lists, or a word of its name says so, whole, as a path's segment
    says it or as one of :data:`WORDS` does: each vendor names its own. The
    few names that open nothing are :data:`OPEN_KEYS`, and so is what one of
    :data:`OPEN_WORDS` at the end says is no credential, and a number of
    ``tokens`` that a limit of a rate counts."""
    whole = _spelled(name)
    return whole in HEADERS or whole in NAMED_HEADERS or any(_names_one(cut) for cut in _cuts(name))


def _names_one(cut: list[str]) -> bool:
    """Whether one of the words of a header's name says that its value is a
    credential."""
    if _names_authorization(cut):
        return True
    rated = _RATE.search("-".join(cut)) is not None
    words = [word for word in cut if word]
    opened = _opened(words)
    for at in range(len(words)):
        if not opened[at] and _says(words, at, rated):
            return not _ends_open(words)
    return False


def _says(words: list[str], at: int, rated: bool) -> bool:
    """Whether the word at ``at`` of a header's name names a credential. A
    limit of a rate counts ``tokens``, but for those that are named, as
    access tokens are."""
    word = words[at]
    if rated and word == "tokens" and not (at and is_a_key_name(f"{words[at - 1]}-{word}")):
        return False
    plain = word.rstrip("0123456789")
    one = plain.removesuffix("s")
    return names_a_key(word) or one in WORDS


def _opened(words: list[str]) -> list[bool]:
    """Which of ``words`` are those of one of :data:`OPEN_KEYS`."""
    opened = [False] * len(words)
    for key in OPEN_KEYS:
        held = key.split("-")
        for at in range(len(words)):
            named = slice(at, at + len(held))
            if words[named] == held:
                opened[named] = [True] * len(held)
    return opened


def _ends_open(words: list[str]) -> bool:
    """Whether ``words``, which hold one, end with one of
    :data:`OPEN_WORDS`, whichever of :data:`OPEN_ENDS` stands behind it. One
    that says a credential is none of the last, so a word is in front of it."""
    return words[-2 if words[-1] in OPEN_ENDS else -1] in OPEN_WORDS


def _holds_white(text: str) -> bool:
    return any(character in WHITE for character in text)


def _is_key(text: str) -> bool:
    """Whether ``text``, of no ``/``, reads as a key: it is read as a path of
    a segment."""
    segment = f"/{text}"
    return path_without_credentials(segment) != segment


def _address(url: str) -> str:
    """A URL, in which every secret is a marker, as one is shown. One with
    white space within it is no URL, and what it holds is withheld."""
    return REDACTED if _holds_white(trimmed(url)) else url_without_credentials(url)


def _shown_word(word: str) -> str:
    """A word of a text, as a URL is shown where it is one: it holds a
    ``://``, or a query with a parameter in it."""
    _, _, query = word.partition("?")
    return _address(word) if "://" in word or "=" in query else word


def _is_url(value: str) -> bool:
    """Whether ``value`` is, whole, a URL, or a path with a query."""
    opens = _SCHEMED.match(value) is not None or (value.startswith("/") and "?" in value)
    return opens and not _holds_white(value)


def _urls_within(value: str) -> str:
    """``value``, a text, with each URL in it as a URL is shown. What parts
    one from what is around it is white space, a quote, a ``<`` or a ``>``,
    none of which a URL holds. A ``,`` or a ``;`` may be a part of its query,
    and goes with it."""
    shown: list[str] = []
    start = 0
    for at, one in enumerate(value):
        if one in WHITE or one in _AROUND_A_URL:
            shown.append(_shown_word(value[start:at]))
            shown.append(one)
            start = at + 1
    shown.append(_shown_word(value[start:]))
    return "".join(shown)


def _authorization(value: str) -> str:
    """The value of an ``Authorization`` with its credential withheld, and
    all of it where it opens with none of the schemes. A marker that stands
    there stays."""
    scheme, _, _ = value.partition(" ")
    return _after(value, " ") if upper(scheme) in _WRITTEN_SCHEMES else _hidden(value)


def _masked(name: str, value: str) -> str:
    """The value of a header that carries a credential with a marker in
    place of it: a cookie's name stays, and so does what follows its
    value."""
    lowered = _lower(name)
    if lowered == "set-cookie":
        cookie, sign, rest = value.partition(";")
        return _after(cookie, "=") + sign + rest
    if lowered == "cookie":
        return ";".join(_after(cookie, "=") for cookie in value.split(";"))
    return _hidden(value)


def _after(value: str, sign: str) -> str:
    """``value`` with what follows its first ``sign`` withheld, or all of it
    without one."""
    held = value.find(sign) + 1
    return value[:held] + _hidden(value[held:])


def _hidden(held: str) -> str:
    return held if not held or _MARKER.fullmatch(held) is not None else REDACTED


def _refresh(value: str) -> str:
    """The value of a ``Refresh`` with the URL after its time shown as a URL
    is, by the steps the HTML standard reads one in: a time, a ``;``, a ``,``
    or white space, and the URL, after ``url=`` or not and in quotes or not.
    What follows the closing quote is read by nobody and withheld. A value
    that is no ``Refresh`` is shown as a URL whole."""
    opens = _REFRESH.match(value)
    if opens is None:
        return _address(value)
    front, url = opens.group(), value[opens.end() :]
    if not url.startswith(('"', "'")):
        return front + _address(url)
    quote = url[0]
    given, closed, after = url[1:].partition(quote)
    return front + quote + _address(given) + closed + (REDACTED if trimmed(after) else after)


def _percent_decoded(text: str) -> str | None:
    """What ``text`` stands for, every byte of it, or ``None`` where an
    escape in it is none, or what it stands for is no UTF-8."""
    if _NO_ESCAPE.search(text) is not None:
        return None
    try:
        return unquote_to_bytes(text).decode()
    except UnicodeError:
        return None


def _parameter(name: str, held: str) -> str:
    """The value of a link's parameter as it is shown: ``anchor`` is a URL,
    and so may each word of another be. One whose name says it is a
    credential is withheld, and so is one written with escapes, by a
    backslash or as RFC 8187 has it after a ``*``, where it would lose
    something written without them."""
    if names_a_key(name):
        return REDACTED
    extended = name.endswith("*")
    anchor = _lower(name.removesuffix("*") if extended else name) == "anchor"
    if not extended and "\\" not in held:
        return _parameter_shown(anchor, held)
    read = _percent_decoded(held) if extended else held.replace("\\", "")
    return held if read is not None and _parameter_shown(anchor, read) == read else REDACTED


def _parameter_shown(anchor: bool, text: str) -> str:
    if anchor:
        return _address(text)
    return " ".join(_shown_word(word) for word in text.split(" "))


class _Links:
    """The value of a ``Link``, read by RFC 8288 from its start on."""

    __slots__ = ("_at", "_shown", "_value")

    def __init__(self, value: str) -> None:
        self._value = value
        self._shown: list[str] = []
        self._at = 0

    def shown(self) -> str:
        """The value with the target of each link and each parameter that
        holds a URL shown as a URL is, and nothing of it where it is no list
        of links: where a credential stands is not told then."""
        return "".join(self._shown) if self._are_read() else REDACTED

    def _are_read(self) -> bool:
        while True:
            # An empty element of a list is passed over.
            self._shown.append(self._taken(_BETWEEN_LINKS))
            if self._is_at(_END):
                return True
            if not self._takes("<"):
                return False
            target = self._taken(_TARGET)
            if not self._takes(">"):
                return False
            self._shown.append(f"<{_address(target)}>")
            if not self._are_parameters_read():
                return False

    def _are_parameters_read(self) -> bool:
        """Whether what follows a target is parameters, up to the next link
        or the end."""
        while True:
            self._shown.append(self._taken(_BLANK))
            if self._is_at(_LINK_ENDS):
                return True
            if not self._takes(";"):
                return False
            self._shown.append(";" + self._taken(_BLANK))
            if not self._is_parameter_read():
                return False

    def _is_parameter_read(self) -> bool:
        name = self._taken(_PARAMETER_NAME)
        self._shown.append(name + self._taken(_BLANK))
        if not self._takes("="):
            return bool(name) or self._is_at(_PARAMETER_ENDS)
        if not name:
            return False
        self._shown.append("=" + self._taken(_BLANK))
        if not self._takes('"'):
            self._shown.append(_parameter(name, self._taken(_UNQUOTED)))
            return True
        quoted = _QUOTED.match(self._value, self._at)
        if quoted is None:
            return False
        self._shown.append('"' + _parameter(name, quoted.group(1)) + '"')
        self._at = quoted.end()
        return True

    def _is_at(self, wanted: re.Pattern[str]) -> bool:
        """Whether ``wanted`` is here, which is not passed."""
        return wanted.match(self._value, self._at) is not None

    def _taken(self, wanted: re.Pattern[str]) -> str:
        """What is from here on that ``wanted`` takes, which is passed."""
        found = wanted.match(self._value, self._at)
        if found is None:
            return ""
        self._at = found.end()
        return found.group()

    def _takes(self, sign: str) -> bool:
        """Whether ``sign`` stands here, which is passed."""
        stands = self._value.startswith(sign, self._at)
        if stands:
            self._at += len(sign)
        return stands


def _announces(text: str) -> bool:
    """Whether a word of ``text`` says that a credential follows."""
    return names_a_key(text) or any(word in PROTOCOL_NAMES for word in _NOT_A_WORD.split(_lower(text)))


def _is_a_name(text: str) -> bool:
    """Whether ``text`` is, whole, what announces a credential."""
    return is_a_key_name(text) or _lower(text) in PROTOCOL_NAMES


def _is_mixed(word: str) -> bool:
    """Whether a word holds letters and digits, and is no version, as ``v2``
    is."""
    number = word[1:] if word.startswith(("v", "V")) else word
    return any(one in _DIGITS for one in number) and not all(one in _DIGITS for one in number)


def _without_front(name: str) -> str:
    """A sub-protocol that names a credential, with what stands in front of
    that name withheld where it may be the credential itself: a ``:`` or a
    ``=`` stands behind it, as in ``given:token`` and ``given:access-token``,
    or a word of it holds letters and digits, as ``hunter2`` does, and is no
    version. ``openai-api-key`` is shown whole."""
    parts = _SIGN.split(name)
    # What names a credential does by one of its words, so the last is not
    # looked past.
    signed = zip(parts[::2], parts[1::2], strict=False)
    front = [part for pair in takewhile(lambda pair: not _announces(pair[0]), signed) for part in pair]
    before = "".join(front)
    if any(map(_is_mixed, front)):
        # The sign in front of the name stays.
        return REDACTED + before[-1] + name.removeprefix(before)
    joined = max(before.rfind(":"), before.rfind("="))
    return name if joined < 0 else REDACTED + name[joined:]


def _goes_on_as_a_name(more: str) -> bool:
    """Whether ``more``, the words joined to one that announces a credential,
    are a part of its name: such names, of which the last may be of several
    words."""
    while (joint := _JOINT.search(more)) is not None and _is_a_name(more[: joint.start()]):
        more = more[joint.end() :]
    return _is_a_name(more)


def _held_after_a_name(name: str) -> int | None:
    """Where in a sub-protocol the credential begins that a part of it
    announces, or ``None`` where none does, or where it announces the next
    one. ``openai-api-key`` and ``session-refresh-token`` are names to their
    end."""
    for part in _PART.finditer(name):
        for word in _WORD.finditer(name, part.start(), part.end()):
            if _announces(word.group()):
                more = name[word.end() : part.end()]
                if more and not _goes_on_as_a_name(more[1:]):
                    return word.end() + 1
                return part.end() + 1 if name[part.end() :] else None
    return None


class _SubProtocols:
    """The sub-protocols of a ``Sec-WebSocket-Protocol`` as they are shown,
    read one after another. Some services take a credential as one, since a
    browser sends no header of its own: after a name that says so,
    ``api-key.<key>``, ``token-<token>`` or ``access_token, <token>``, or as
    it is. The lines of the header are one list, so the credential may stand
    in another line than its name."""

    __slots__ = ("_after_a_name",)

    def __init__(self) -> None:
        # Whether the last sub-protocol names a credential, which the next is.
        self._after_a_name = False

    def shown(self, value: str) -> str:
        """The value of the header, a list, with each shown in its place."""
        shown: list[str] = []
        for element in value.split(","):
            rest = element.lstrip(" \t")
            name = rest.rstrip(" \t")
            shown.append(element.removesuffix(rest) + self._offered(name) + rest.removeprefix(name))
        return ",".join(shown)

    def _offered(self, name: str) -> str:
        """The next one as it is shown. An empty one is none, and is passed
        over."""
        if not name:
            return name
        after = self._after_a_name
        self._after_a_name = False
        if after and not _is_a_name(name):
            return REDACTED
        held = _held_after_a_name(name)
        if held is not None:
            # A name at its end may still announce the next.
            self._after_a_name = _announces(_SIGN.split(name)[-1])
            # What stands in front may hold a key of its own.
            front = name[:held]
            return REDACTED if _is_key(front) else _without_front(front) + REDACTED
        if _is_key(name):
            return REDACTED
        self._after_a_name = _announces(name)
        return _without_front(name) if self._after_a_name else name


class _Values:
    """The values of headers as they are shown, one after another: the lines
    of a ``Sec-WebSocket-Protocol`` are read as the one list they are."""

    __slots__ = ("_protocols",)

    def __init__(self) -> None:
        self._protocols = _SubProtocols()

    def shown(self, name: str, value: SecretText) -> str:
        """The value of the header ``name`` as it is shown, after those read
        before it."""
        bare = value.redacted_with(lambda _: REDACTED)
        if _is_address(name):
            return _address(bare)
        spelled = _spelled(name)
        if spelled == "link":
            return _Links(bare).shown()
        if spelled == "refresh":
            return _refresh(bare)
        if spelled == "sec-websocket-protocol":
            return self._protocols.shown(bare)
        if _authorizes(name):
            return _authorization(value.redacted())
        if withholds(name):
            return _masked(name, value.redacted())
        shown = _address(bare) if _is_url(bare) else _urls_within(bare)
        return value.redacted() if shown == bare else shown


@final
class SecretHeader(_Redacted):
    """A header whose value may carry a credential: its name, and its value
    as a :class:`SecretText`. It is shown as ``name: value``, with its
    secrets redacted, and where the name says the value is a credential, as
    ``Authorization`` and ``X-Api-Key`` do, what was given as plain text is
    withheld too; a URL, as in ``Location``, is shown without its
    credentials."""

    __slots__ = ("_name", "_value")

    _name: str
    _value: SecretText

    def __init__(self, name: str, value: str | Secret | SecretText) -> None:
        if not isinstance(name, str):
            raise TypeError("a header's name is a str")
        object.__setattr__(self, "_name", name)
        object.__setattr__(self, "_value", SecretText.of(value))

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a SecretHeader is shown one way, which a subclass could change")

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError("a SecretHeader is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError("a SecretHeader is not changed")

    @property
    def name(self) -> str:
        """Its name, as it was given."""
        return self._name

    @property
    def value(self) -> SecretText:
        """Its value, the credentials in it."""
        return self._value

    @staticmethod
    def withholds(name: str) -> bool:
        """Whether what shows a header of this name withholds its value,
        since the name says that it is a credential, as those of
        ``Authorization`` and ``X-Api-Key`` do."""
        if not isinstance(name, str):
            raise TypeError("a header's name is a str")
        return withholds(name)

    @staticmethod
    def shown(headers: Iterable[SecretHeader]) -> list[str]:
        """Each of ``headers`` as it is shown, ``name: value``, where the
        lines of one header are read as the one list they are: a credential
        given as a ``Sec-WebSocket-Protocol`` may stand in another line than
        its name."""
        values = _Values()
        shown: list[str] = []
        for header in headers:
            if not isinstance(header, SecretHeader):
                raise TypeError("what is shown as a header is a SecretHeader")
            shown.append(f"{header._name}: {values.shown(header._name, header._value)}")
        return shown

    def redacted(self) -> str:
        """The name, and the value with its secrets redacted, as
        :meth:`shown` shows it alone."""
        [shown] = SecretHeader.shown((self,))
        return shown
