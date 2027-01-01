"""The one rule for a setting's name that holds a credential, which the
withholder reads a settings line by and the redact package reads an
application's settings by, and what a name says about the value after it."""

from __future__ import annotations

import re
from typing import Final

from ._unicode import is_alphabetic, is_alphanumeric, is_lowercase, words

CREDENTIAL_WORDS: Final = ("KEY", "PASS", "SECRET", "TOKEN", "PRIVATE", "CREDENTIAL", "BEARER")
"""The words that name a credential itself: a setting called by one is
secret, and a path segment after one is the credential it names."""

ACCOUNT_WORDS: Final = ("AUTH", "USER", "SESSION", "COOKIE")
"""The words that name the account or the sign-in a credential belongs to: a
setting called by one is secret too. A path segment after one is not
withheld, because a path names accounts and sign-ins by their routes."""

WHOLE_WORDS: Final = ("SID", "PHPSESSID")
"""Names that are a credential only as a whole word, being too short to look
for inside a longer one: ``SID`` is a session cookie, and ``INSIDE`` is not
one. A word of a name is what stands between characters that are no ASCII
letter or digit."""

SECRET_HEADERS: Final = ("AUTHORIZATION", "PROXY-AUTHORIZATION", "COOKIE", "SET-COOKIE")
"""Headers whose whole value is a credential, whatever it is written in: a
scheme comes first and the credential second, and a cookie line is a list
of pairs, so the rest of the line goes."""

CREDENTIAL_ENDINGS: Final = (
    "_password",
    "_passwd",
    "_pwd",
    "_wachtwoord",
    "_passphrase",
    "_secret",
    "_token",
    "_api_key",
    "_access_key",
    "_auth_key",
    "_private_key",
    "_secret_key",
    "_signing_key",
    "_session_id",
    "_encryption_key",
    "_master_key",
    "_hmac_key",
    "_license_key",
)
"""What the name of a credential ends with, whatever it is for:
``DB_PASSWORD``, ``githubToken``, ``RAILS_MASTER_KEY``. An ending and not a
word within, so that ``max_tokens`` and ``API_KEY_FILE`` are none."""

SEGMENT_WORDS: Final = ("PASSCODE", "PASSKEY")
"""Words that name a credential where a path segment holds one whole, beside
the credential words and what the name of a credential ends with."""

KEY_NAMES: Final = (
    "access_key",
    "access_token",
    "api_key",
    "api_token",
    "auth_key",
    "auth_token",
    "bearer",
    "bearer_token",
    "client_key",
    "client_secret",
    "credential",
    "csrf_token",
    "device_token",
    "id_token",
    "key",
    "pass",
    "passcode",
    "passkey",
    "passphrase",
    "passwd",
    "password",
    "personal_access_token",
    "private",
    "private_key",
    "pwd",
    "refresh_token",
    "secret",
    "secret_key",
    "session_token",
    "signing_key",
    "token",
    "wachtwoord",
    "webhook_secret",
)
"""The names of a credential, whole: after one of a path's segments that names
a credential, what is one of these is a name too, and anything else is the
credential, though it ends in such a word."""

COMMIT_WORDS: Final = (
    "archive",
    "blame",
    "blob",
    "blobs",
    "check-runs",
    "commit",
    "commits",
    "compare",
    "diff",
    "patch",
    "raw",
    "rev",
    "revision",
    "revisions",
    "statuses",
    "tree",
    "trees",
)
"""The path segments after which forty hexadecimal digits are a commit's hash.
Anywhere else they are as likely a token, which several code hosts write so."""

_WORD: Final = re.compile(r"[A-Z]+(?![a-z\u0080-\U0010ffff])|[A-Z]?[a-z\u0080-\U0010ffff]+")
"""A word of a path segment, written in one case or with a capital first:
what stands between digits, separators and changes of case. A letter outside
ASCII is part of a word, and has no case here."""

_ASCII_UPPER: Final = str.maketrans("abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ")
_ASCII_LOWER: Final = str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz")
_ASCII_ALPHANUMERIC: Final = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789")


def upper(text: str) -> str:
    """``text`` with its ASCII letters raised and every other character as
    it is: ``str.upper`` raises every letter, and ``ß`` into two."""
    return text.translate(_ASCII_UPPER)


def plain_name(name: str) -> str:
    """``name`` as a setting's name or a key is compared: in lower case,
    without the ``_``, ``-`` and spaces that part its words, so ``TO_KEN``,
    ``to-ken`` and ``token`` are one name."""
    return "".join(character for character in name if character not in "_- ").translate(_ASCII_LOWER)


_KEY_NAMES: Final = frozenset(plain_name(name) for name in KEY_NAMES)

_ENDINGS: Final = tuple(upper(plain_name(ending)) for ending in CREDENTIAL_ENDINGS)


def holds_a_credential_word(segment: str) -> bool:
    """Whether ``segment`` holds one of the words that name a credential
    anywhere, read without its ``_``, ``-`` and spaces."""
    joined = upper(plain_name(segment))
    return any(word in joined for word in CREDENTIAL_WORDS)


def is_secret(name: str) -> bool:
    """Whether a setting's value must be withheld when configuration is
    shown: its name holds one of the credential or account words anywhere,
    read without its ``_``, ``-`` and spaces, or one of the whole words as a
    word of its own, without regard to ASCII case."""
    joined = upper(plain_name(name))
    if any(word in joined for word in (*CREDENTIAL_WORDS, *ACCOUNT_WORDS)):
        return True
    raised = upper(name)
    word = []
    for character in (*raised, ""):
        if character in _ASCII_ALPHANUMERIC:
            word.append(character)
            continue
        if "".join(word) in WHOLE_WORDS:
            return True
        word = []
    return False


def hides_the_line(name: str) -> bool:
    """Whether a name is a header whose whole value is a credential."""
    return upper(name) in SECRET_HEADERS


def reads_as_name(text: str) -> bool:
    """Whether a run of text is written the way a setting is named: one word,
    of the characters names are built from."""
    return text != "" and all(is_alphanumeric(character) or character in "_-." for character in text)


def names_a_field(word: str) -> bool:
    """Whether a word reads as the name of a field rather than as a word in a
    sentence: it carries a separator, it shouts, or it changes case within
    itself. The marker words are ordinary English, and a clause that ends on
    one keeps its sentence."""
    return not all(
        is_alphabetic(character) and (at == 0 or is_lowercase(character)) for at, character in enumerate(word)
    )


def reads_as_setting(name: str, value: str) -> bool:
    """Whether a name and what follows it read as a setting rather than as
    the front of a sentence. A credential's name, whole and in small letters,
    is one whatever follows it: ``password: correct horse battery`` is a
    passphrase, and nobody opens a sentence with a small letter."""
    return names_a_field(name) or len(words(value)) == 1 or _is_a_small_key_name(name)


def _is_a_small_key_name(name: str) -> bool:
    """Whether ``name`` is, whole, a credential's name and opens with a
    small letter."""
    return name[:1] != "" and is_lowercase(name[0]) and is_a_key_name(name)


def names_a_key(segment: str) -> bool:
    """Whether a path segment names a credential, so the segment after it is
    that credential: one of its words does, whole. ``/keys/`` and
    ``/accessTokens/`` do, ``/keyboard/`` and ``/monkey/`` only hold the
    letters."""
    return any(_is_credential(word) for word in segment_words(segment))


def is_a_key_name(text: str) -> bool:
    """Whether ``text`` is, whole, the name of a credential, ``access_token``
    or ``API-Keys``, and not a text that holds such a word or ends in one:
    after a name, ``my-secret-9f2`` and ``hunter2token`` are the credential the
    name announced. A route's placeholder, ``{key}``, is a name too."""
    placeholder = text.startswith("{") and text.endswith("}")
    plain = plain_name(text[1:-1] if placeholder else text)
    return plain in _KEY_NAMES or plain.removesuffix("s") in _KEY_NAMES


def names_a_commit(segment: str) -> bool:
    """Whether forty hexadecimal digits after ``segment`` are a commit's
    hash."""
    return segment.translate(_ASCII_LOWER) in COMMIT_WORDS


def segment_words(segment: str) -> list[str]:
    """The words of a path segment, each written in one case or with a
    capital first."""
    return _WORD.findall(segment)


def _is_credential(word: str) -> bool:
    """Whether ``word``, or the one it is the plural of, is a credential's
    name or ends with one."""
    raised = upper(word)
    return any(
        one in CREDENTIAL_WORDS or one in SEGMENT_WORDS or one.endswith(_ENDINGS)
        for one in (raised, raised.removesuffix("S"))
    )
