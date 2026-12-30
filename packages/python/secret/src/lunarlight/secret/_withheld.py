"""Keeps a credential out of anything an operator is shown.

A service that fails while authenticating says so with the credential in
hand, and that sentence becomes an error's detail, a condition and a
notification. So the withholding happens at the one place every such
sentence passes through, rather than at each place that makes one.

Two shapes arrive here, told apart by shape. A settings line is a name, a
separator and a value, and its name is one word with a value after it. A
sentence has a colon in it because English does, and reading the front of a
sentence as a name is how a diagnosis loses its diagnosis. So where there is
a name to read, the name decides and withholding is the default; where there
is none, only the narrow rules that read as configuration wherever they
appear fire.

A character is a code point, as Rust counts one, and white space is
Unicode's, so a line is cut into words where the Rust crate cuts it.
"""

from __future__ import annotations

import re
from collections.abc import Callable
from typing import Final, NamedTuple, NoReturn, final

from lunarlight_native import whole

from . import _names as names
from ._secret import REDACTED, Secret, _Redacted
from ._unicode import WHITE, trimmed, words

_SHORT: Final = 3
"""The most characters of a piece that says nothing of what it stands in:
``Q4``, ``v2`` and ``3D`` are in titles, and a key is cut as short. The words
of a name are as long on the average at the least."""

_MOST_NUMBER: Final = 4
"""The most digits of a number that ends words written together."""

_COMMIT: Final = 40
"""The length of a commit's hash."""

KEY_PREFIXES: Final[dict[str, tuple[str, int]]] = {
    "AIza": ("_-", 30),
    "AKIA": ("", 16),
    "ASIA": ("", 16),
    "ATATT": ("_=-", 41),
    "ATBB": ("", 24),
    "GOCSPX-": ("_-", 10),
    "SG.": ("._-", 61),
    "cfat_": ("_-", 40),
    "cfk_": ("_-", 40),
    "cfoat_": ("._-", 20),
    "cfut_": ("_-", 40),
    "doo_v1_": ("", 64),
    "dop_v1_": ("", 64),
    "dor_v1_": ("", 64),
    "gho_": ("", 20),
    "ghp_": ("", 20),
    "ghr_": ("", 20),
    "ghs_": ("", 20),
    "ghu_": ("", 20),
    "github_pat_": ("_", 20),
    "glagent-": ("._-", 20),
    "glcbt-": ("._-", 20),
    "gldt-": ("._-", 20),
    "glft-": ("._-", 20),
    "glimt-": ("._-", 20),
    "gloas-": ("._-", 20),
    "glpat-": ("._-", 20),
    "glptt-": ("._-", 20),
    "glrt-": ("._-", 20),
    "glsoat-": ("._-", 20),
    "hf_": ("", 34),
    "lin_api_": ("", 40),
    "lin_oauth_": ("", 40),
    "mat_": ("_", 20),
    "mcr_": ("_", 20),
    "mct_": ("_", 20),
    "npm_": ("", 36),
    "pypi-AgEI": ("_-", 61),
    "rk_live_": ("", 10),
    "rk_test_": ("", 10),
    "shpat_": ("", 32),
    "shpca_": ("", 32),
    "shppa_": ("", 32),
    "shprt_": ("", 32),
    "shpss_": ("", 32),
    "sk-": ("", 32),
    "sk-admin-": ("_-", 20),
    "sk-ant-": ("_-", 20),
    "sk-proj-": ("_-", 20),
    "sk-svcacct-": ("_-", 20),
    "sk_live_": ("", 10),
    "sk_test_": ("", 10),
    "syt_": ("_", 20),
    "whsec_": ("+=", 10),
    "xapp-": ("-", 10),
    "xoxa-": ("-", 10),
    "xoxb-": ("-", 10),
    "xoxc-": ("-", 10),
    "xoxd-": ("-", 10),
    "xoxe-": ("-", 10),
    "xoxo-": ("-", 10),
    "xoxp-": ("-", 10),
    "xoxr-": ("-", 10),
    "xoxs-": ("-", 10),
    "ya29.": ("._-", 10),
}
"""What the keys of a vendor open with, the characters beside letters and
digits that may follow, and how many follow at the least: those make a key of
it, though they read as words. Fewer are the rest of a name, as in
``hf_transfer``. The crate says where each is from."""

KEY_KINDED: Final = ("sk-ant-",)
"""Those of ``KEY_PREFIXES`` after which a key says its kind and version,
``api03-``, before what is counted. Without them, ``sk-ant-`` opens a slug."""

_JOINTS: Final = "_:.=+-"
"""What parts the pieces of a name or of a key."""

KEY_PIECES: Final = {"COMMIT": _COMMIT, "JOINTS": _JOINTS, "MOST_NUMBER": _MOST_NUMBER, "SHORT": _SHORT}
"""What tells a key from a name, as the crate's tables name it."""

_PASSED_OVER: Final = ("", ".", "..")
"""The segments that are none: a client takes the last two out of a path."""

_KINDS: Final = ("digit", "capital", "small")

KEY_LENGTH: Final = 20
"""The shortest run that reads as a key where it stands as a path segment of
its own: longer than any word or version a path is built from, and shorter
than the keys services put there."""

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
_SMALL_HEX: Final = frozenset("0123456789abcdef")
_FOREIGN: Final = re.compile(f"[^A-Za-z0-9{_JOINTS}]+")
_FOREIGN_ESCAPE: Final = re.compile("%[89A-Fa-f][0-9A-Fa-f]")
_PREFIXED: Final = re.compile(
    "(?<![A-Za-z0-9])(?:"
    + "|".join(
        f"{re.escape(prefix)}{'[a-z]{2,8}[0-9]{2}-' if prefix in KEY_KINDED else ''}[A-Za-z0-9{joints}]{{{least}}}"
        for prefix, (joints, least) in KEY_PREFIXES.items()
    )
    + ")"
)
_SHORTEST_KEY: Final = min(KEY_LENGTH, *(len(prefix) + least for prefix, (_, least) in KEY_PREFIXES.items()))
"""The fewest characters of a text that reads as a key: of the shortest key a
prefix opens, or of a run drawn at random."""

_ONE_KIND: Final = tuple(map(re.compile, ("[0-9]", "[A-Z]", "[a-z]")))
_PATH_OPENS: Final = re.compile(r"[/?#]")
_HOST_ENDS: Final = re.compile(f"[/?#{re.escape(''.join(sorted(WHITE)))}]")
_WHITE: Final = re.compile(f"[{re.escape(''.join(sorted(WHITE)))}]")
_COLON: Final = re.compile(":")
_NO_DIGIT: Final = re.compile(r"\D", re.ASCII)
_CLOSES: Final = re.compile("@")
_ADDRESS_OPENS: Final = re.compile("://")
_JOINT: Final = re.compile(f"[{_JOINTS}]")
_NUMBERED: Final = re.compile(r"([A-Za-z]*)(\d*)", re.ASCII)
_SCHEME_CUT: Final = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*:[/\\]+")
_DIGEST: Final = re.compile(r"[0-9a-f]+")
_HASH: Final = re.compile(r"sha\d+|md5", re.ASCII | re.IGNORECASE)
_VERSION: Final = re.compile(r"v?\d+(?:\.[0-9A-Za-z+-]+)*", re.ASCII)
_ADDRESS: Final = re.compile(r"\d+(?:\.\d+){3}", re.ASCII)
_SCHEMED: Final = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*://")
_OPENER: Final = re.compile(r";|%3[BbFf]|%23")
_EQUALS: Final = re.compile(r"=|%3[Dd]")
_ESCAPE: Final = re.compile(r"%[0-7][0-9A-Fa-f]")
_SLASH: Final = re.compile(r"(/|%2[Ff])")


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


def _jwt_in(text: str, start: int) -> tuple[int, int] | None:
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


@final
class Login(_Redacted):
    """An address that carries a login in front of its host, shown with its
    login withheld, ``postgres://[REDACTED]@db/app``, wherever Python shows
    a value. It is not pickled and is not JSON; the login leaves only
    through :meth:`expose_login`."""

    __slots__ = ("_login", "_rest", "_scheme")

    _scheme: str
    _login: Secret
    _rest: str

    def __init__(self, scheme: str, login: str, rest: str) -> None:
        object.__setattr__(self, "_scheme", scheme)
        object.__setattr__(self, "_login", Secret(whole(login)))
        object.__setattr__(self, "_rest", rest)

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a Login is shown one way, which a subclass could change")

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError("a Login is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError("a Login is not changed")

    @property
    def scheme(self) -> str:
        """What stands before ``://``."""
        return self._scheme

    @property
    def rest(self) -> str:
        """The rest, from the ``@`` that closes the login on."""
        return self._rest

    def expose_login(self) -> str:
        """The login, up to its closing ``@``, for the code that uses it and
        nothing else."""
        return self._login.expose()

    def redacted(self) -> str:
        """The address with its login withheld."""
        return f"{self._scheme}://{REDACTED}{self._rest}"


def _find(text: str, wanted: Callable[[str], bool], start: int = 0) -> int:
    """Where in ``text`` from ``start`` the first character ``wanted`` takes
    is, or its length where there is none."""
    for at in range(start, len(text)):
        if wanted(text[at]):
            return at
    return len(text)


def _read(text: str) -> str:
    """What ``text`` stands for: each percent-encoded ASCII character as the
    character, once, so ``%253A`` is ``%3A``. Everything a rule of an address
    asks for is ASCII, so any other escape stays as it is written."""
    return _ESCAPE.sub(lambda escape: chr(int(escape.group()[1:], 16)), text)


def _written_at(text: str, read_at: int, at: int = 0) -> int:
    """Where in ``text`` the character stands that is ``read_at`` past the
    one at ``at``, in what the text stands for."""
    for _ in range(read_at):
        at += 1 if _ESCAPE.match(text, at) is None else 3
    return at


class _Ahead:
    """Where in a text the next match of a pattern is, asked for places that
    only grow, so no character is looked at twice however often it is asked."""

    __slots__ = ("_at", "_pattern", "_text", "looked")

    def __init__(self, text: str, pattern: re.Pattern[str]) -> None:
        self._text = text
        self._pattern = pattern
        self._at = -1
        self.looked = 0
        """How many characters were looked at."""

    def __call__(self, start: int) -> int:
        """Where the first match from ``start`` on is, or the length of the
        text where there is none."""
        if self._at < start:
            found = self._pattern.search(self._text, start)
            self._at = len(self._text) if found is None else found.start()
            self.looked += self._at - start + 1
        return self._at


class _LastAt:
    """Where the last ``@`` in front of an end is, looked for once for each
    end."""

    __slots__ = ("_at", "_ends", "_text", "looked")

    def __init__(self, text: str) -> None:
        self._text = text
        self._ends = self._at = -1
        self.looked = 0
        """How many characters were looked at."""

    def __call__(self, start: int, ends: int) -> int | None:
        """The last ``@`` from ``start`` to ``ends``, or nothing."""
        if self._ends != ends:
            self._ends, self._at = ends, self._text.rfind("@", start, ends)
            self.looked += ends - start
        return self._at if self._at >= start else None


class Logins:
    """The logins in a text, each asked for by where an address's ``://``
    ends, for places that only grow: a text of many addresses is read once,
    and not once for each of them.

    Where a segment ends is asked ahead of them. After an escaped ``@`` that
    closes no login, since it stands in what a segment is given, an address
    that opens in front of it is read on from there, so it may lose more than
    its login, and never less."""

    __slots__ = (
        "_address",
        "_authority",
        "_closes",
        "_colon",
        "_digits",
        "_host",
        "_host_ends",
        "_text",
        "_white",
        "path",
    )

    def __init__(self, text: str) -> None:
        self._text = text
        self.path = _Ahead(text, _PATH_OPENS)
        self._colon = _Ahead(text, _COLON)
        self._digits = _Ahead(text, _NO_DIGIT)
        self._closes = _Ahead(text, _CLOSES)
        self._address = _Ahead(text, _ADDRESS_OPENS)
        self._white = _Ahead(text, _WHITE)
        self._host_ends = _Ahead(text, _HOST_ENDS)
        self._authority = _LastAt(text)
        self._host = _LastAt(text)

    @property
    def looked(self) -> int:
        """How many characters were looked at."""
        ahead = (self.path, self._colon, self._digits, self._closes, self._address, self._white, self._host_ends)
        return sum(one.looked for one in ahead) + self._authority.looked + self._host.looked

    def ends(self, start: int) -> int | None:
        """Where the login ends in what follows an address's ``://``, from
        ``start`` on: at the ``@`` that closes it, or nothing where the address
        carries none.

        Where the authority holds no ``@``, an authority of
        ``<name>:<password>`` followed in the same word by an ``@`` is a
        password cut short by a ``/``, ``?`` or ``#`` it should have encoded,
        and the login runs to the last ``@`` in front of the host. An authority
        without a colon is a host, one whose colon is followed only by digits
        is a host and its port, and one that opens on ``[`` is an IPv6 address.
        """
        ends = self.path(start)
        closes = self._authority(start, ends)
        if closes is not None:
            return closes
        colon = self._colon(start)
        if colon >= ends or self._text[start] == "[" or self._digits(colon + 1) >= ends:
            return None
        # The `@` has to stand in the same word and in front of any other address.
        at = self._closes(ends)
        if at == len(self._text) or self._white(ends) < at or self._address(ends) < at:
            return None
        # From there the host is read as an authority is, within the word.
        more = self._host(at + 1, self._host_ends(at + 1))
        return at if more is None else more


def login(value: str) -> Login | None:
    """Where a URL carries a login in front of its host: what stands before
    ``://``, the login, and the rest from its ``@`` on. Read out of the
    authority alone, so an ``@`` in a path or a query is not mistaken for
    one, and at the last ``@`` in it, which is the one every client splits
    on."""
    scheme, found, rest = value.partition("://")
    if not found:
        return None
    at = Logins(rest).ends(0)
    return None if at is None else Login(scheme, rest[:at], rest[at:])


def _login_written(rest: str, read: str) -> int | None:
    """Where the login ends in ``rest``, which stands for ``read``: as it is
    written first, since a ``/`` that is percent-encoded is a part of a
    login."""
    at = Logins(rest).ends(0)
    if at is not None:
        return at
    at = Logins(read).ends(0)
    if at is None:
        return None
    at = _written_at(rest, at)
    ends = _find(rest, lambda character: character in "/?#", at)
    return None if _in_given(rest[:ends], at) else at


def _login_without_scheme(url: str) -> str | None:
    """What follows the login of a URL written without its scheme, from its
    ``@`` on. A text that opens with a ``/`` is a path, whose ``@`` is its
    own, and so is an ``@`` past the first ``/``, as in
    ``packages/@scope/name``. A version after it makes a package of what
    stands in front, ``name@1.2.3``, unless that holds a ``:``."""
    at = _login_written(url, _read(url))
    cut = _SCHEME_CUT.match(url)
    if at is None and cut is not None:
        # A scheme with a slash too few, `https:/<login>@host`.
        at = _login_written(url[cut.end() :], _read(url[cut.end() :]))
        at = None if at is None else cut.end() + at
    if at is None or at == 0:
        return None
    login = _read(url[:at])
    host = _read(url[at:])[1:]
    host = host[: _find(host, lambda character: character in "/?#")]
    versioned = _VERSION.fullmatch(host) is not None and _ADDRESS.fullmatch(host) is None
    return None if login.startswith("/") or (versioned and ":" not in login) else url[at:]


def _name_and_given(segment: str) -> tuple[str, str, str]:
    """A path segment's name, what opens the parameters it is given, and
    those: from the first ``;``, or ``;``, ``?`` or ``#`` that is
    percent-encoded, where a ``=`` stands somewhere after it, or where a key
    stands after such a ``#``. Without them the name is the whole segment and
    the rest is empty."""
    opener = _OPENER.search(segment)
    if opener is None:
        return segment, "", ""
    opens, given = opener.group(), segment[opener.end() :]
    if _EQUALS.search(given) is None and not (opens == "%23" and _reads_as_key(_read(given))):
        return segment, "", ""
    return segment[: opener.start()], opens, given


def _in_given(address: str, at: int) -> bool:
    """Whether ``at`` is within the parameters of the last segment of
    ``address``, which are withheld as such: an escaped ``@`` there closes no
    login."""
    starts = address.rfind("/", 0, at) + 1
    name, _, _ = _name_and_given(address[starts:])
    return at >= starts + len(name)


def _within_path(value: str, shown: Callable[[str], str]) -> str:
    """``value`` with its path as ``shown`` answers it, where it is an
    address with a path."""
    scheme, _, rest = value.partition("://")
    authority, slash, path = rest.partition("/")
    # A slash in a query or a fragment opens no path.
    if not slash or "?" in authority or "#" in authority:
        return value
    return f"{scheme}://{authority}/{shown(path)}"


def _before_a_commit(text: str) -> str:
    """What stands in front of the ``@`` in ``text`` where a commit's hash
    follows it, as in ``/actions/checkout@<hash>``, and otherwise all of it.
    After the name of a credential, forty hexadecimal digits are that
    credential, and what is in front may be one itself. It is asked of a
    segment behind another alone, as what none is in front of is a login as
    likely."""
    name, _, digest = text.rpartition("@")
    is_a_commit = len(digest) == _COMMIT and _SMALL_HEX.issuperset(digest)
    return name if name != "" and is_a_commit and not names.names_a_key(name) else text


def _reads_as_key(text: str, *, after_a_commit_word: bool = False) -> bool:
    """Whether ``text`` reads as a key rather than as a name: it opens a word
    with what a vendor's keys open with, or a run of ASCII letters and digits
    in it, with ``-``, ``_``, ``:``, ``.``, ``=`` and ``+`` between them, is
    drawn at random, or all its runs together are. Another character, a ``!``
    or an ``é``, percent-encoded or not, ends a run, and hides none.

    ``after_a_commit_word`` is whether forty hexadecimal digits in it are a
    commit's hash."""
    if len(text) < _SHORTEST_KEY:
        # Most segments are a word or two, and are let go by their length.
        return False
    # An escape of a byte past ASCII is a part of a letter, as in
    # `Universit%C3%A9`, and its digits are none of the text's.
    text = _FOREIGN_ESCAPE.sub(" ", text)
    if _PREFIXED.search(text) is not None:
        return True
    if sum(kind.search(text) is not None for kind in _ONE_KIND) < 2:
        # Of one kind of characters, each piece is a word or a number.
        return False
    runs = [run for run in _FOREIGN.split(text) if run != ""]
    whole = ["_".join(runs)] if len(runs) > 1 else []
    return any(_is_drawn(run, after_a_commit_word) for run in (*runs, *whole))


def _is_drawn(run: str, after_a_commit_word: bool) -> bool:
    """Whether ``run`` is long, and holds

    - a piece that is long on its own, and mixes letters with digits or
      capitals with small letters, or
    - a capital, a small letter and a digit, in what is no word.

    A name is told by its pieces: a title, a slug, a date and a version are
    made of words and numbers. A digest after the name of its hash,
    ``sha256:…``, is a name."""
    if len(run) < KEY_LENGTH:
        return False
    pieces = _undigested(_JOINT.split(run), after_a_commit_word)
    drawn = [piece for piece in pieces if not _is_words(piece)]
    if any(len(piece) >= KEY_LENGTH for piece in drawn):
        return True
    kinds = {_kind(character) for piece in drawn for character in piece}
    keyed = any(len(piece) > _SHORT for piece in drawn)
    worded = any(len(piece) > _SHORT and _is_words(piece) for piece in pieces)
    return len(kinds) == len(_KINDS) and (keyed or not worded)


def _undigested(pieces: list[str], after_a_commit_word: bool) -> list[str]:
    """``pieces`` without a digest after the name of its hash, and without a
    commit's where a word in front says it is one."""

    def is_digest(before: str, piece: str) -> bool:
        commit = after_a_commit_word and len(piece) == _COMMIT
        hashed = commit or _HASH.fullmatch(before) is not None
        return hashed and _DIGEST.fullmatch(piece) is not None

    return [piece for before, piece in zip(["", *pieces], pieces, strict=False) if not is_digest(before, piece)]


def _is_words(piece: str) -> bool:
    """Whether ``piece`` is a number, a word in one case or with a capital
    first, or words written together, ``getUserById2``: those are three
    letters long on the average at the least, and what is drawn at random
    changes case sooner."""
    numbered = _NUMBERED.fullmatch(piece)
    if numbered is None:
        return False
    letters, number = numbered.groups()
    if letters == "" or number == "":
        return letters == "" or _joined(letters) or len(names.segment_words(letters)) == 1
    return len(number) <= _MOST_NUMBER and _joined(letters)


def _joined(letters: str) -> bool:
    """Whether ``letters``, of both cases, are words written together."""
    cased = {_kind(character) for character in letters}
    return len(cased) > 1 and len(letters) >= _SHORT * len(names.segment_words(letters))


def _kind(character: str) -> str:
    """Whether ``character`` is a digit, a capital or a small letter."""
    if character <= "9":
        return "digit"
    return "capital" if character <= "Z" else "small"


def _lines(text: str) -> list[str]:
    """The lines of ``text`` as Rust reads them: cut at each line feed,
    without a carriage return before it, and with no line after a last line
    feed. A carriage return that ends the text is kept."""
    every = text.split("\n")
    last = every.pop()
    ended = [line.removesuffix("\r") for line in every]
    return ended if last == "" else [*ended, last]


class _Announced(NamedTuple):
    """What a piece of a path says of the next one."""

    name: bool
    """That it is a credential."""
    commit: bool
    """That forty hexadecimal digits in it are a commit's hash."""
    owned: bool
    """That it stands behind another that is shown, as a name behind its
    owner's does."""


_NOTHING: Final = _Announced(name=False, commit=False, owned=False)


class Withholder:
    """The rules, showing a marker in place of a value.

    What a caller chooses is the marker, and the list a settings line is
    read against, never the splitting: one line cannot be read as a setting
    in one place and as a sentence in another.
    """

    __slots__ = ("_marker",)

    _marker: str

    def __init__(self) -> None:
        self._marker = REDACTED

    @classmethod
    def of(cls, marker: str = REDACTED) -> Withholder | None:
        """The rules, showing ``marker`` in place of a value, or ``None``
        where the marker is blank: a value replaced by nothing reads as a
        value that was never there."""
        if trimmed(marker) == "":
            return None
        held = cls()
        held._marker = marker
        return held

    @property
    def marker(self) -> str:
        """What is shown in place of a value."""
        return self._marker

    def withheld(self, line: str) -> str:
        """One line of prose as it is safe to show, with the marker words
        answering about names."""
        return self.withheld_by(line, lambda name: not names.is_secret(name))

    def withheld_text(self, text: str) -> str:
        """Every line of ``text``, each withheld where it carries a
        credential."""
        return "\n".join(self.withheld(line) for line in _lines(text))

    def excerpt(self, said: str, most: int) -> str:
        """At most ``most`` characters of ``said``, withheld before it is
        cut, so that a credential the cut goes through is withheld whole: a
        URL's password is known by the ``@`` after it, which a cut before it
        takes away.

        Four times as many characters, and 1024 at the least, are withheld
        before the cut, and the cut is withheld again, which may make the
        excerpt longer: what reads as a sentence whole, such as
        ``Session: a b``, can read as a credential cut short. ``most`` is a
        count: a whole number, not negative.

        A credential can still run past what is read: a JWT of a few
        kilobytes is known by the ``.`` after its claims, which is not read.
        So where ``said`` goes on past what is read, its last word, which
        that end cuts, is withheld whole wherever the excerpt reaches into it.
        """
        if isinstance(most, bool) or not isinstance(most, int):
            raise TypeError("the most characters of an excerpt is an int")
        if most < 0:
            raise ValueError("the most characters of an excerpt is not negative")
        read = said[: max(4 * most, 1024)]
        if len(read) < len(said):
            read = self._without_last_word(read)
        return self.withheld_text(self.withheld_text(read)[:most])

    def _without_last_word(self, read: str) -> str:
        """``read`` with its last word, what follows its last white space, as
        the marker: a word cut short is read as nothing else could be."""
        start = len(read)
        while start > 0 and read[start - 1] not in WHITE:
            start -= 1
        return read[:start] + self._marker if start < len(read) else read

    def withheld_by(self, given: str, vouched_for: Callable[[str], bool]) -> str:
        """One line as it is safe to show: a setting whose name
        ``vouched_for`` does not take keeps its name and loses its value.

        The separator is whichever of ``:`` and ``=`` comes first, because
        either can appear inside the other's value. What stands before it is
        a name only where it is one and what follows is a value rather than
        a clause; a sentence is read for the credentials inside it instead.
        """
        # A JWT is known by its shape wherever it stands, before the line is
        # read for a name: no list vouches for one.
        line = self._without_tokens(given)
        at = _find(line, lambda character: character in ":=")
        if at == len(line):
            return line
        name, separator, value = line[:at], line[at], line[at + 1 :]
        # A name with nothing after it opens a block, and a value an earlier
        # pass withheld has nothing left to take.
        if trimmed(value) == "" or self._already_withheld(value):
            return line
        named = trimmed(name)
        if names.hides_the_line(named):
            return f"{name}{separator} {self._marker}"
        if not names.reads_as_name(named) or not names.reads_as_setting(named, value) or vouched_for(named):
            return self._withheld_within(line)
        return f"{name}{separator} {self._marker}"

    def without_query(self, value: str) -> str:
        """A value with anything after its question mark withheld: an
        address is worth showing and the key riding in its query string is
        not, and which parameter holds it cannot be told."""
        address, found, _ = value.partition("?")
        return f"{address}?{self._marker}" if found else value

    def without_credentials(self, value: str) -> str:
        """A value with every place a URL can carry a credential in
        withheld: the query, a fragment of parameters, the login in front of
        each host, and a path segment that is a key."""
        shown = _within_path(self._addressed(value), self._without_given)
        return self._without_fragment(self.without_query(shown))

    def path_without_credentials(self, path: str) -> str:
        """A path held without the address it is of, such as a request's
        target, with every place it can carry a credential in withheld, as
        :meth:`without_credentials` withholds them in the whole address. A
        text that opens with no ``/`` may be an address written without its
        scheme, so what stands before an ``@`` in it goes as a login does."""
        rest = _login_without_scheme(path)
        login = "" if rest is None else self._marker
        shown = self._without_given(self._without_keys(self._without_logins(path if rest is None else rest)))
        return f"{login}{self._without_parameters(self.without_query(shown))}"

    def _without_fragment(self, value: str) -> str:
        """A value with a fragment of parameters withheld wholesale, as a
        query is: only in an address, and only where the fragment holds a
        parameter, since ``#top`` is a place on a page."""
        address, _, _ = value.partition("#")
        return self._without_parameters(value) if "://" in address else value

    def _without_parameters(self, value: str) -> str:
        """The value with what follows its ``#`` withheld where it holds a
        parameter or a key."""
        address, _, fragment = value.partition("#")
        fragment = _read(fragment)
        if "=" in fragment or _reads_as_key(fragment):
            return f"{address}#{self._marker}"
        return value

    def _addressed(self, value: str) -> str:
        return _within_path(self._without_logins(value), self._without_keys)

    def _without_logins(self, value: str) -> str:
        """The value with the login in front of every host in it withheld,
        whole: a token can be the name. An address inside another's path may
        be percent-encoded, and so may the ``@`` that closes a login, so each
        is found in what the value stands for, and what is not withheld is
        kept as it is written."""
        shown: list[str] = []
        read = _read(value)
        written, standing = Logins(value), Logins(read)
        kept = raw = stood = 0
        while (found := read.find("://", stood)) >= 0:
            raw, stood = _written_at(value, found + 3 - stood, raw), found + 3
            at = written.ends(raw)
            if at is None and (ends := standing.ends(stood)) is not None:
                at = _written_at(value, ends - stood, raw)
                # Its segment is read up to the next address, whose own it is not.
                following = read.find("://", ends)
                stops = len(value) if following < 0 else _written_at(value, following - ends, at)
                if _in_given(value[raw : min(stops, written.path(at))], at - raw):
                    at = None
            if at is not None:
                shown += (value[kept:raw], self._marker)
                stood += len(_read(value[raw:at]))
                kept = raw = at
        return "".join((*shown, value[kept:]))

    def _without_keys(self, path: str) -> str:
        """``path``, with its query and its fragment, with every segment
        that is a key withheld: one after a segment that names a credential,
        and one that is long and dense enough to read as a key on its own. A
        segment is read by what it stands for, so ``bot<id>%3A<token>`` is
        the key ``bot<id>:<token>`` is, and is withheld as it is written."""
        ends = _find(path, lambda character: character in "?#")
        announced = _NOTHING
        segments: list[str] = []
        for segment in self._without_tokens(path[:ends]).split("/"):
            name, opener, given = _name_and_given(segment)
            # An empty segment is none, nor is one a client takes out, and
            # stands between a name and its credential.
            if _read(name) in _PASSED_OVER:
                segments.append(segment)
                continue
            # What follows a credential's name is the credential, whole,
            # whatever it says, but for another name. In any other name, a `/`
            # that is percent-encoded parts it as one does a path.
            whole = announced.name and not names.is_a_key_name(name)
            pieces = [name] if whole else _SLASH.split(name)
            for at in range(0, len(pieces), 2):
                pieces[at], announced = self._piece(pieces[at], announced, whole)
            segments.append(f"{''.join(pieces)}{opener}{given}")
        return f"{'/'.join(segments)}{path[ends:]}"

    def _piece(self, written: str, announced: _Announced, whole: bool) -> tuple[str, _Announced]:
        """A piece of a segment as it is shown, and what it says of the next,
        where the one in front ``announced`` this one. It is the ``whole``
        segment where that is the credential, whatever it says."""
        piece = _read(written)
        if not whole and piece in _PASSED_OVER:
            return written, announced
        named = whole or (announced.name and not names.is_a_key_name(piece))
        if named or self._holds_key(piece, announced):
            return (written if self._already_withheld(piece) else self._marker), _NOTHING
        return written, _Announced(names.names_a_key(piece), names.names_a_commit(piece), owned=True)

    def _holds_key(self, name: str, announced: _Announced) -> bool:
        """Whether ``name`` reads as a key, or holds a JWT."""
        read = _before_a_commit(name) if announced.owned else name
        return _reads_as_key(read, after_a_commit_word=announced.commit) or self._without_tokens(name) != name

    def _without_given(self, path: str) -> str:
        """``path``, with its query and its fragment, with the parameters of
        each of its segments withheld. It is for a value that is a URL, and
        no part of :meth:`withheld`: in prose, what follows a ``;`` is as
        often the next pair of a connection string, which is read by its
        name."""
        ends = _find(path, lambda character: character in "?#")
        segments: list[str] = []
        for segment in path[:ends].split("/"):
            name, opener, _ = _name_and_given(segment)
            segments.append(f"{name}{opener}{self._marker}" if opener else name)
        return f"{'/'.join(segments)}{path[ends:]}"

    def _already_withheld(self, value: str) -> bool:
        """Whether what stands after a separator is the front of the marker,
        left by an earlier pass."""
        return self._marker.startswith(trimmed(value))

    def _withheld_within(self, line: str) -> str:
        """A line of prose, with any credential in it withheld. A line that
        needed nothing is returned as it came, and one that did is rebuilt
        from its words.

        The rules for one word are applied in turn, each to what the one
        before it left: the address rules first, the setting rule next, then
        each pair of the word, and the query and fragment rules last.
        """
        safe: list[str] = []
        redact_next = False
        for token in words(line):
            if redact_next:
                redact_next = False
                safe.append(token if self._already_withheld(token) else self._marker)
                continue
            header = token[:-1] if token.endswith(":") else None
            if header is not None and names.hides_the_line(header):
                safe.extend((token, self._marker))
                break
            shown = self._withheld_word(token)
            safe.append(shown)
            # `api_key: abc123`, where what stands in front of the colon is a
            # field's name and not a sentence's word.
            redact_next = (
                shown == token and header is not None and names.is_secret(header) and names.names_a_field(header)
            )
        rebuilt = " ".join(safe)
        return rebuilt if self._marker in rebuilt else line

    def _withheld_word(self, token: str) -> str:
        """One word of prose with the rules for one word applied in turn,
        each to what the one before it left."""
        addressed = self._addressed(token)
        set_ = self._joined(addressed)
        paired = self._paired(addressed if set_ is None else set_)
        queried = self._queried(paired)
        return self._without_fragment(paired if queried is None else queried)

    def _joined(self, token: str) -> str | None:
        """One token that is a whole setting, ``api_key=abc123`` or
        ``api_key:abc123``, withheld, from the first ``:`` or ``=`` whose
        name is secret."""
        for at in sorted(found for found in (token.find(":"), token.find("=")) if found >= 0):
            if names.is_secret(token[:at]):
                value = token[at + 1 :]
                if value != "" and not self._already_withheld(value):
                    return f"{token[: at + 1]}{self._marker}"
                return None
        return None

    def _paired(self, word: str) -> str:
        """A word of pairs, ``a=1&token=<token>``, with the value of every
        pair whose name is secret withheld."""
        return re.sub(r"[^&;]+", lambda pair: self._joined(pair.group(0)) or pair.group(0), word)

    def _queried(self, token: str) -> str | None:
        """One token carrying a query of parameters, with the query withheld
        wholesale."""
        _, found, query = token.partition("?")
        return self.without_query(token) if found and "=" in query else None

    def _without_tokens(self, text: str) -> str:
        """``text`` with each JWT in it as the marker."""
        shown: list[str] = []
        at = 0
        while (found := _jwt_in(text, at)) is not None:
            start, end = found
            shown.extend((text[at:start], self._marker))
            at = end
        shown.append(text[at:])
        return "".join(shown)


_STANDARD: Final = Withholder()


def withheld(line: str) -> str:
    """One line of prose as it is safe to show. See :meth:`Withholder.withheld`."""
    return _STANDARD.withheld(line)


def withheld_by(line: str, vouched_for: Callable[[str], bool]) -> str:
    """One line, where ``vouched_for`` says which names keep their values."""
    return _STANDARD.withheld_by(line, vouched_for)


def withheld_text(text: str) -> str:
    """Every line of ``text``, each withheld where it carries a credential."""
    return _STANDARD.withheld_text(text)


def excerpt(said: str, most: int) -> str:
    """At most ``most`` characters of ``said``, withheld before it is cut.
    See :meth:`Withholder.excerpt`."""
    return _STANDARD.excerpt(said, most)


def without_query(value: str) -> str:
    """A value with anything after its question mark withheld."""
    return _STANDARD.without_query(value)


def without_credentials(value: str) -> str:
    """A value with every place a URL can carry a credential in withheld."""
    return _STANDARD.without_credentials(value)


def url_without_credentials(url: str) -> str:
    """The text of a URL, whole or not, with every place it can carry a
    credential in withheld: ``without_credentials`` finds an address by its
    ``://``, and what a caller holds as a URL is one without it too."""
    if _SCHEMED.match(url) is not None:
        return without_credentials(url)
    if url.startswith("//"):
        return without_credentials(f"https:{url}").removeprefix("https:")
    return path_without_credentials(url)


def path_without_credentials(path: str) -> str:
    """A path held without the address it is of, with every place it can
    carry a credential in withheld."""
    return _STANDARD.path_without_credentials(path)
