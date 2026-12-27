"""The rules a header is shown by, written a second time from their wording.

``http``'s crate writes the drawn vectors of ``vectors/http/credential/`` itself, so those
answers cannot show that the crate is right. This module reads the rules as
the crate's docs say them, on this package's own names, keys and URLs, and
holds the vectors to that: a change of a rule is made in both, or fails here.

It says nothing of ``Link`` and ``Refresh``, whose grammar the vectors written
by hand hold.
"""

from __future__ import annotations

import re
from collections.abc import Callable
from typing import Final

import pytest

from lunarlight.secret import SecretText, _names
from lunarlight.secret._withheld import path_without_credentials
from lunarlight_testing import read, tables, vector

REDACTED: Final = "[REDACTED]"
LISTS: Final = tables("http")["WITHHELD"]
SCHEMES: Final = {scheme.lower() for scheme in LISTS["SCHEMES"]}
PROTOCOL_NAMES: Final = set(LISTS["PROTOCOL_NAMES"])
NAMED_WHOLE: Final = {*LISTS["HEADERS"], *LISTS["NAMED"]}


def is_marker(text: str) -> bool:
    """Whether ``text`` is what a secret is shown as, and nothing else."""
    return re.fullmatch(r"\[REDACTED(:[^\]\s]{1,128})?\]", text) is not None


def url(value: str) -> str:
    """A URL is shown without its credentials. With white space within it, it
    is none, and nothing of it is shown."""
    return REDACTED if re.search(r"\s", value.strip()) else SecretText.of(value).without_credentials()


def authorization(value: str) -> str:
    """Of an ``Authorization``, only a scheme that is known is shown. A marker
    is a secret that is redacted already, and stays."""
    scheme, space, held = value.partition(" ")
    if space and scheme.lower() in SCHEMES:
        return f"{scheme} {held if held == '' or is_marker(held) else REDACTED}"
    return value if value == "" or is_marker(value) else REDACTED


def announces(text: str) -> bool:
    """Whether a word of ``text`` says that a credential follows."""
    return _names.names_a_key(text) or not PROTOCOL_NAMES.isdisjoint(re.split(r"[^a-z0-9]+", text.lower()))


def is_name(text: str) -> bool:
    """Whether ``text`` is, whole, what announces a credential."""
    return _names.is_a_key_name(text) or text.lower() in PROTOCOL_NAMES


def reads_as_key(text: str) -> bool:
    return path_without_credentials(f"/{text}") != f"/{text}"


def withholds(name: str) -> bool:
    """Whether the value of the header ``name`` is a credential.

    A list says it of the whole name. Otherwise its words do, which stand
    between a ``-`` and a ``_`` and where a capital follows a small letter or a
    digit, each in the singular or the plural. Any with ``authorization`` in it
    is one. Read from its front, a word that names a credential says so, and
    one after it that says a number, a time or a choice takes it back. The keys
    that open nothing are no such words, nor is the ``tokens`` a limit of a rate
    counts."""
    written = name.strip().replace("_", "-")
    if written.lower() in NAMED_WHOLE:
        return True
    words = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "-", written).lower()
    if re.search(r"(?<![^-])authorizations?(?![^-])", words):
        return True
    counts = re.search(r"rate-?limit", words) is not None
    for key in LISTS["OPEN_KEYS"]:
        words = words.replace(key, "")
    says = False
    for word in words.split("-"):
        if word in LISTS["OPEN_WORDS"]:
            says = False
        elif word == "tokens" and counts:
            continue
        elif _names.names_a_key(word) or word in LISTS["WORDS"] or word.removesuffix("s") in LISTS["WORDS"]:
            says = True
    return says


def protocol(text: str) -> tuple[str, bool]:
    """One sub-protocol as it is shown, and whether the next is a credential.

    It is words and the signs between them. The credential begins after the
    first word that announces one, or after the words a ``-`` or a ``_`` joins
    to it, where each is a credential's name, or the last ones together are:
    ``session-refresh-token`` is one name, and of ``token-given-token`` the
    second word is the credential. What announces at the end announces the next
    sub-protocol."""
    whole = REDACTED if reads_as_key(text) else text
    parts = re.split(r"([-_.:=])", text)
    for at in range(0, len(parts), 2):
        if not announces(parts[at]):
            continue
        last = at
        while last + 1 < len(parts) and parts[last + 1] in "-_":
            last += 2
        more = at + 2
        while more < last and is_name(parts[more]):
            more += 2
        joined = more > last or is_name("".join(parts[more : last + 1]))
        ends = last if joined else at
        if ends + 1 >= len(parts):
            return whole, whole == text
        front = "".join(parts[: ends + 2])
        return REDACTED if reads_as_key(front) else front + REDACTED, announces(parts[-1])
    return whole, False


def protocols(value: str) -> str:
    """A list of sub-protocols. An empty one is none, and says nothing of the
    next."""
    shown: list[str] = []
    after_a_name = False
    for element in value.split(","):
        one = element.strip(" \t")
        if one == "":
            shown.append(element)
        elif after_a_name and not is_name(one):
            after_a_name = False
            shown.append(element.replace(one, REDACTED, 1))
        else:
            written, after_a_name = protocol(one)
            shown.append(element.replace(one, written, 1))
    return ",".join(shown)


def any_other(value: str) -> str:
    """The value of a header no list names is shown as a URL where the whole of
    it is one, or a path with a query."""
    addressed = re.match(r"[A-Za-z][A-Za-z0-9+.-]*://|/[^?]*\?", value) is not None
    return url(value) if addressed and re.search(r"\s", value) is None else value


@pytest.mark.parametrize(
    ("drawn", "rule"),
    [
        ("any-other", any_other),
        ("authorizations", authorization),
        ("locations", url),
        ("sub-protocols", protocols),
    ],
)
def test_the_drawn_headers_are_what_the_rules_say(drawn: str, rule: Callable[[str], str]) -> None:
    case = f"credential/drawn/{drawn}"
    given, expected = vector(dict(read("http"))[case], "http", case)
    assert [rule(text) for text in given["texts"]] == expected["ok"]


def test_the_drawn_names_are_withheld_as_the_rule_says() -> None:
    case = "credential/names/drawn"
    given, expected = vector(dict(read("http"))[case], "http", case)
    assert [withholds(name) for name in given["texts"]] == expected["ok"]
    assert {True, False} == set(expected["ok"])
