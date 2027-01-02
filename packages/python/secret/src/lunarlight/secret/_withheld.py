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
from ._jwt import jwt_in
from ._secret import REDACTED, Secret, _Redacted
from ._unicode import WHITE, lines, trimmed, words_around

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

KEY_LENGTH: Final = 20
"""The shortest run that reads as a key where it stands as a path segment of
its own: longer than any word or version a path is built from, and shorter
than the keys services put there."""

_A_COMMIT: Final = re.compile(f"[0-9a-f]{{{_COMMIT}}}")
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

_KINDS: Final = tuple(map(re.compile, ("[0-9]", "[A-Z]", "[a-z]")))
_PATH_OPENS: Final = re.compile(r"[/?#]")
_PATH_OPENED: Final = re.compile("[^/?#]*/")
"""An authority and the slash that opens its path: one in a query or a
fragment opens none."""
_HOST_ENDS: Final = re.compile(f"[/?#{re.escape(''.join(sorted(WHITE)))}]")
_COLON: Final = re.compile(":")
_NO_DIGIT: Final = re.compile(r"\D", re.ASCII)
_ADDRESS_OPENS: Final = re.compile("://")
_WORD_ENDS: Final = re.compile(f"@|://|[{re.escape(''.join(sorted(WHITE)))}]")
"""What closes a login cut short, or ends the word or the address it is in."""
_SEPARATES: Final = re.compile("[:=]")
_JOINT: Final = re.compile(f"[{_JOINTS}]")
_NUMBERED: Final = re.compile(r"([A-Za-z]*)(\d*)", re.ASCII)
_SCHEME_CUT: Final = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*:[/\\]+")
_DIGEST: Final = re.compile(r"[0-9a-f]+")
_HASH: Final = re.compile(r"(?ai:sha\d+|md5)")
_VERSION: Final = re.compile(r"v?\d+(?:\.[0-9A-Za-z+-]+)*", re.ASCII)
_ADDRESS: Final = re.compile(r"\d+(?:\.\d+){3}", re.ASCII)
_SCHEMED: Final = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*://")
_OPENER: Final = re.compile(r";|%3[BbFf]|(?P<fragment>%23)")
_QUERY_ENDS: Final = re.compile(r"[#\"\\]")
"""What ends a path's query in prose: a quote around the path does too."""
_EQUALS: Final = re.compile(r"=|%3[Dd]")
_ESCAPE: Final = re.compile(r"%[0-7][0-9A-Fa-f]")
_STANDS_FOR_ONE: Final = re.compile(f"{_ESCAPE.pattern}|(?s:.)")
"""What a text stands for one character by: an escape, or the character."""
_SLASH: Final = re.compile(r"(/|%2[Ff])")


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


def _places(text: str) -> list[int]:
    """Where in ``text`` each character of what it stands for is written, and
    behind them where it ends."""
    return [*(one.start() for one in _STANDS_FOR_ONE.finditer(text)), len(text)]


class _Ahead:
    """Where in a text the next match of a pattern is, asked for places that
    only grow, so no character is looked at twice however often it is asked."""

    __slots__ = ("_at", "_pattern", "_text")

    def __init__(self, text: str, pattern: re.Pattern[str]) -> None:
        self._text = text
        self._pattern = pattern
        self._at: int | None = None

    def __call__(self, start: int) -> int:
        """Where the first match from ``start`` on is, or the length of the
        text where there is none."""
        if self._at is None or self._at < start:
            found = self._pattern.search(self._text, start)
            self._at = len(self._text) if found is None else found.start()
        return self._at


class _LastAt:
    """Where the last ``@`` in front of an end is, looked for once for each
    end."""

    __slots__ = ("_found", "_text")

    def __init__(self, text: str) -> None:
        self._text = text
        self._found: dict[int, int] = {}
        """The last ``@`` by the end it stands in front of: of the end last
        asked for alone, since the ends only grow."""

    def __call__(self, start: int, ends: int) -> int | None:
        """The last ``@`` from ``start`` to ``ends``, or nothing."""
        if ends not in self._found:
            self._found = {ends: self._text.rfind("@", start, ends)}
        at = self._found[ends]
        return at if at >= start else None


class Logins:
    """The logins in a text, each asked for by where an address's ``://``
    ends, for places that only grow: a text of many addresses is read once,
    and not once for each of them.

    Where a segment ends is asked ahead of them. After an escaped ``@`` that
    closes no login, since it stands in what a segment is given, an address
    that opens in front of it is read on from there, so it may lose more than
    its login, and never less."""

    __slots__ = ("_authority", "_colon", "_digits", "_host", "_host_ends", "_text", "_word_ends", "path")

    def __init__(self, text: str) -> None:
        self._text = text
        self.path = _Ahead(text, _PATH_OPENS)
        self._colon = _Ahead(text, _COLON)
        self._digits = _Ahead(text, _NO_DIGIT)
        self._word_ends = _Ahead(text, _WORD_ENDS)
        self._host_ends = _Ahead(text, _HOST_ENDS)
        self._authority = _LastAt(text)
        self._host = _LastAt(text)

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
        # Where no colon stands in the authority, what is asked for after one
        # is behind its end.
        if self._text.startswith("[", start) or self._digits(self._colon(start) + 1) >= ends:
            return None
        # The `@` has to stand in the same word and in front of any other address.
        at = self._word_ends(ends)
        if not self._text.startswith("@", at):
            return None
        # From there the host is read as an authority is, within the word, and
        # the last `@` may be this one.
        return self._host(at, self._host_ends(at))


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
    at = _places(rest)[at]
    ends = _find(rest, lambda character: character in "/?#", at)
    return None if _in_given(rest[:at], rest[at:ends]) else at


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
    if not at:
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
    if _EQUALS.search(given) is None and not (opener["fragment"] is not None and _reads_as_key(_read(given))):
        return segment, "", ""
    return segment[: opener.start()], opens, given


def _in_given(front: str, rest: str) -> bool:
    """Whether the ``@`` that ``rest`` opens with is within the parameters of
    the last segment of the address of ``front`` and ``rest``, which are
    withheld as such: an escaped ``@`` there closes no login."""
    _, _, before = front.rpartition("/")
    name, _, _ = _name_and_given(f"{before}{rest}")
    return before.startswith(name)


def _within_path(value: str, shown: Callable[[str], str]) -> str:
    """``value`` with its path as ``shown`` answers it, where it is an
    address with a path."""
    scheme, _, rest = value.partition("://")
    opens = _PATH_OPENED.match(rest)
    if opens is None:
        return value
    return f"{scheme}://{opens.group()}{shown(rest[opens.end() :])}"


def _before_a_commit(text: str) -> str:
    """What stands in front of the ``@`` in ``text`` where a commit's hash
    follows it, as in ``/actions/checkout@<hash>``, and otherwise all of it.
    After the name of a credential, forty hexadecimal digits are that
    credential, and what is in front may be one itself. It is asked of a
    segment behind another alone, as what none is in front of is a login as
    likely."""
    name, _, digest = text.rpartition("@")
    return name if name and _A_COMMIT.fullmatch(digest) is not None and not names.names_a_key(name) else text


def _around_tokens(text: str) -> list[str]:
    """What stands in front of each JWT in ``text``, and behind the last."""
    around: list[str] = []
    at = 0
    while (found := jwt_in(text, at)) is not None:
        start, ends = found
        around.append(text[at:start])
        at = ends
    return [*around, text[at:]]


def _reads_as_key(text: str, after_a_commit_word: bool = False) -> bool:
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
    runs = [run for run in _FOREIGN.split(text) if run]
    return any(_is_drawn(run, after_a_commit_word) for run in (*runs, "_".join(runs)))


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
    of_every_kind = all(kind.search("".join(drawn)) is not None for kind in _KINDS)
    keyed = any(len(piece) > _SHORT for piece in drawn)
    worded = any(len(piece) > _SHORT and _is_words(piece) for piece in pieces)
    return of_every_kind and (keyed or not worded)


def _undigested(pieces: list[str], after_a_commit_word: bool) -> list[str]:
    """``pieces`` without a digest after the name of its hash, and without a
    commit's where a word in front says it is one."""

    def is_digest(before: str, piece: str) -> bool:
        if after_a_commit_word and _A_COMMIT.fullmatch(piece) is not None:
            return True
        return _HASH.fullmatch(before) is not None and _DIGEST.fullmatch(piece) is not None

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
    if not letters or not number:
        return not letters or _joined(letters) or not names.segment_words(letters)[1:]
    return len(number) <= _MOST_NUMBER and _joined(letters)


def _joined(letters: str) -> bool:
    """Whether ``letters``, of both cases, are words written together."""
    if letters.islower() or letters.isupper():
        return False
    return len(letters) >= _SHORT * len(names.segment_words(letters))


class _Announced(NamedTuple):
    """What a piece of a path says of the next one."""

    name: bool
    """That it is a credential."""
    suspect: bool
    """That a strict reading takes it for one, which is kept apart: what the
    rules withhold without that reading, they withhold with it."""
    commit: bool
    """That forty hexadecimal digits in it are a commit's hash."""
    owned: bool
    """That it stands behind another that is shown, as a name behind its
    owner's does."""


_NOTHING: Final = _Announced(name=False, suspect=False, commit=False, owned=False)

_RUN: Final = re.compile(r"[0-9A-Za-z]{20,}")


def _is_mixed(run: str) -> bool:
    """Whether ``run``, of ASCII letters and digits, holds both."""
    return not (run.isdigit() or run.isalpha())


def _without_runs(text: str, marker: str) -> str:
    """``text`` with each run of 20 ASCII letters and digits or more that
    holds both as ``marker``."""
    return _RUN.sub(lambda run: marker if _is_mixed(run.group()) else run.group(), text)


class Withholder:
    """The rules, showing a marker in place of a value.

    What a caller chooses is the marker, and the list a settings line is
    read against, never the splitting: one line cannot be read as a setting
    in one place and as a sentence in another.
    """

    __slots__ = ("_marker", "_strict")

    _marker: str
    _strict: bool

    def __init__(self) -> None:
        self._marker = REDACTED
        self._strict = False

    @classmethod
    def of(cls, marker: str = REDACTED) -> Withholder | None:
        """The rules, showing ``marker`` in place of a value, or ``None``
        where the marker is blank: a value replaced by nothing reads as a
        value that was never there."""
        if not trimmed(marker):
            return None
        held = cls()
        held._marker = marker
        return held

    @property
    def marker(self) -> str:
        """What is shown in place of a value."""
        return self._marker

    @property
    def is_strict(self) -> bool:
        """Whether what only may be a credential is withheld too, as
        :meth:`strict` says."""
        return self._strict

    def strict(self) -> Withholder:
        """The same rules, withholding what only may be a credential as well,
        for a surface where one shown costs more than a name lost:

        - a path segment that holds a credential's word anywhere names the
          next one: ``/rsskey/<key>``, and so ``/keyboard/layout`` too;
        - every run of 20 ASCII letters and digits or more that holds both is
          withheld wherever it stands, in a path with its whole segment.

        Whatever the rules withhold without this, they withhold with it."""
        held = Withholder()
        held._marker = self._marker
        held._strict = True
        return held

    def withheld(self, line: str) -> str:
        """One line of prose as it is safe to show, with the marker words
        answering about names."""
        return self.withheld_by(line, lambda name: not names.is_secret(name))

    def withheld_text(self, text: str) -> str:
        """Every line of ``text``, each withheld where it carries a
        credential."""
        return "\n".join(self.withheld(line) for line in lines(text))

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
        reads = max(4 * most, 1024)
        read = said[:reads]
        if said[reads:]:
            read = self._without_last_word(read)
        return self.withheld_text(self.withheld_text(read)[:most])

    def _without_last_word(self, read: str) -> str:
        """``read`` with its last word, what follows its last white space, as
        the marker: a word cut short is read as nothing else could be."""
        start = max(map(read.rfind, WHITE)) + 1
        return read[:start] + self._marker if read[start:] else read

    def withheld_by(self, given: str, vouched_for: Callable[[str], bool]) -> str:
        """One line as it is safe to show: a setting whose name
        ``vouched_for`` does not take keeps its name and loses its value.

        The separator is whichever of ``:`` and ``=`` comes first, because
        either can appear inside the other's value. What stands before it is
        a name only where it is one and what follows is a value rather than
        a clause; a sentence is read for the credentials inside it instead.
        """
        return self._without_runs(self._withheld_line(given, vouched_for))

    def _without_runs(self, shown: str) -> str:
        """``shown``, what the rules left of a text, without the runs that only
        may be a key, where the reading is strict."""
        if not self._strict:
            return shown
        return self._marker.join(_without_runs(part, self._marker) for part in shown.split(self._marker))

    def _holds_a_run(self, piece: str) -> bool:
        """Whether ``piece`` holds a run that a strict reading takes for a
        key."""
        return self._strict and any(map(_is_mixed, _RUN.findall(piece)))

    def _withheld_line(self, given: str, vouched_for: Callable[[str], bool]) -> str:
        """:meth:`withheld_by`, but for the runs a strict reading withholds."""
        # A JWT is known by its shape wherever it stands, before the line is
        # read for a name: no list vouches for one.
        line = self._without_tokens(given)
        found = _SEPARATES.search(line)
        if found is None:
            # Only a path's query can hold a key here, and a line that loses
            # none is kept with its white space.
            asked = map(self._without_key, words_around(line, trimmed(self._marker)))
            return self._withheld_within(line) if any(asked) else line
        name, separator, value = line[: found.start()], found.group(), line[found.end() :]
        # A name with nothing after it opens a block, and a value an earlier
        # pass withheld has nothing left to take.
        if self._already_withheld(value):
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
        return self._without_runs(self._without_fragment(self.without_query(shown)))

    def path_without_credentials(self, path: str) -> str:
        """A path held without the address it is of, such as a request's
        target, with every place it can carry a credential in withheld, as
        :meth:`without_credentials` withholds them in the whole address. A
        text that opens with no ``/`` may be an address written without its
        scheme, so what stands before an ``@`` in it goes as a login does."""
        rest = _login_without_scheme(path)
        login = "" if rest is None else self._marker
        shown = self._without_given(self._without_keys(self._without_logins(path if rest is None else rest)))
        return self._without_runs(f"{login}{self._without_parameters(self.without_query(shown))}")

    def _without_fragment(self, value: str) -> str:
        """A value with a fragment of parameters withheld wholesale, as a
        query is: only in an address, and only where the fragment holds a
        parameter, since ``#top`` is a place on a page."""
        address, _, _ = value.partition("#")
        return self._without_parameters(value) if "://" in address else value

    def _without_parameters(self, value: str) -> str:
        """The value with what follows its ``#`` as :meth:`_shown_behind`
        shows it."""
        address, opens, fragment = value.partition("#")
        return f"{address}{opens}{self._shown_behind(fragment)}"

    def _shown_behind(self, behind: str) -> str:
        """What is shown of what follows the ``?`` or the ``#`` of an address:
        nothing of it where it holds a parameter or a key, and the rest of a
        path where it opens as one, which a page of one address writes its
        routes as: ``#/reset-token/<token>`` and ``#!/reset-token/<token>``."""
        read = _read(behind)
        if "=" in read or _reads_as_key(read) or self._holds_a_run(read):
            return self._marker
        if not read.startswith(("/", "!/")):
            return behind
        # The `!` is no segment of the path.
        path = behind.removeprefix("!")
        return f"{behind.removesuffix(path)}{self._without_keys(path)}"

    def _addressed(self, value: str) -> str:
        return _within_path(self._without_logins(value), self._without_keys)

    def _without_logins(self, value: str) -> str:
        """The value with the login in front of every host in it withheld,
        whole: a token can be the name. An address inside another's path may
        be percent-encoded, and so may the ``@`` that closes a login, so each
        is found in what the value stands for, and what is not withheld is
        kept as it is written."""
        read = _read(value)
        if "://" not in read:
            return value
        shown: list[str] = []
        places = _places(value)
        written, standing = Logins(value), Logins(read)
        kept = 0
        for opens in _ADDRESS_OPENS.finditer(read):
            raw = places[opens.end()]
            if raw <= kept:
                # It stands in the login of the address in front of it.
                continue
            at = written.ends(raw)
            if at is None and (ends := standing.ends(opens.end())) is not None:
                at = places[ends]
                # Its segment is read up to the next address, whose own it is not.
                following = _ADDRESS_OPENS.search(read, ends)
                stops = len(value) if following is None else places[following.start()]
                if _in_given(value[raw:at], value[at : min(stops, written.path(at))]):
                    at = None
            if at is not None:
                shown += (value[kept:raw], self._marker)
                kept = at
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
            suspect = announced.suspect and not names.is_a_key_name(name)
            pieces = [name] if whole else _SLASH.split(name)
            for at in range(0, len(pieces), 2):
                pieces[at], announced = self._piece(pieces[at], announced, whole)
            if suspect and not whole:
                # It goes whole, and what it says of the next is what it says to
                # every reading.
                pieces, announced = [self._hidden(name)], announced._replace(suspect=False)
            segments.append(f"{''.join(pieces)}{opener}{given}")
        return f"{'/'.join(segments)}{path[ends:]}"

    def _piece(self, written: str, announced: _Announced, whole: bool) -> tuple[str, _Announced]:
        """A piece of a segment as it is shown, and what it says of the next,
        where the one in front ``announced`` this one. It is the ``whole``
        segment where that is the credential, whatever it says."""
        piece = _read(written)
        if not whole and piece in _PASSED_OVER:
            return written, announced
        named = not names.is_a_key_name(piece)
        if whole or (announced.name and named) or self._holds_key(piece, announced):
            return self._hidden(written), _NOTHING
        keyed = (announced.suspect and named) or self._holds_a_run(piece)
        says = _Announced(
            names.names_a_key(piece),
            self._strict and not keyed and names.holds_a_credential_word(piece),
            names.names_a_commit(piece),
            owned=True,
        )
        return (self._hidden(written) if keyed else written), says

    def _hidden(self, written: str) -> str:
        """A piece of a path that is a credential, as it is shown: as it is
        where an earlier pass withheld it."""
        return written if self._already_withheld(_read(written)) else self._marker

    def _holds_key(self, name: str, announced: _Announced) -> bool:
        """Whether ``name`` reads as a key, or holds a JWT."""
        read = _before_a_commit(name) if announced.owned else name
        return _reads_as_key(read, after_a_commit_word=announced.commit) or bool(_around_tokens(name)[1:])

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
        """Whether ``value`` holds nothing left to withhold: it is the marker,
        left by an earlier pass, or nothing at all.

        It is the whole marker and never a front of it: a project words its
        own, and under a marker of ``hidden``, ``password: hid`` holds a
        password. A marker an excerpt cut short is written whole again."""
        return trimmed(value) in ("", trimmed(self._marker))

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
        for token in words_around(line, trimmed(self._marker)):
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
        return self._without_asked(self._without_fragment(paired if queried is None else queried))

    def _joined(self, token: str) -> str | None:
        """One token that is a whole setting, ``api_key=abc123`` or
        ``api_key:abc123``, withheld, from the first ``:`` or ``=`` whose
        name is secret."""
        for at in sorted(token.index(sign) for sign in ":=" if sign in token):
            if names.is_secret(token[:at]):
                value = token[at + 1 :]
                if not self._already_withheld(value):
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

    def _without_asked(self, token: str) -> str:
        """One token, with the query of an address or a path shown but for a key."""
        front, asked, rest = token.partition("?")
        if "://" in front:
            query, opens, fragment = rest.partition("#")
            return f"{front}{asked}{self._shown_behind(query)}{opens}{fragment}"
        return self._without_key(token) or token

    def _without_key(self, token: str) -> str | None:
        """A path, as a log writes a request, with its query withheld, or nothing
        where ``token`` is no path or its query asks no key."""
        front, asked, rest = token.partition("?")
        query = _QUERY_ENDS.split(rest)[0]
        # A `\` past the last `/` makes source of it, and no path.
        if front.rfind("/") > front.rfind("\\") and self._asks_a_key(_read(query)):
            return f"{front}{asked}{self._marker}{rest.removeprefix(query)}"
        return None

    def _asks_a_key(self, query: str) -> bool:
        """Whether ``query``, a path's and read, has a secret parameter or is a key."""
        is_keyed = not query.startswith(("/", "!/")) and _reads_as_key(query)
        return is_keyed or any(map(self._joined, re.split("[&;]", query)))

    def _without_tokens(self, text: str) -> str:
        """``text`` with each JWT in it as the marker."""
        return self._marker.join(_around_tokens(text))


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
