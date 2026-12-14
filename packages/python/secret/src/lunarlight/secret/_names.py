"""The one rule for a setting's name that holds a credential, which the
withholder reads a settings line by and the redact package reads an
application's settings by, and what a name says about the value after it."""

from __future__ import annotations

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
        is_alphabetic(character) and (at == 0 or is_lowercase(character))
        for at, character in enumerate(word)
    )


def reads_as_setting(name: str, value: str) -> bool:
    """Whether a name and what follows it read as a setting rather than as
    the front of a sentence."""
    return names_a_field(name) or len(words(value)) == 1


def names_a_key(segment: str) -> bool:
    """Whether a path segment names a credential, so the segment after it is
    that credential."""
    raised = upper(segment)
    return any(word in raised for word in CREDENTIAL_WORDS)
