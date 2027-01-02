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

from lunarlight.secret import SecretHeader, SecretText, _names
from lunarlight.secret._jwt import jwt_in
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
    between a ``-`` and a ``_``, where a capital follows a small letter or a
    digit, and, in a second reading that may withhold it too, where the last of
    three capitals or more opens a word, each in the singular or the plural
    and with a number behind it or none. Any with ``authorization`` in it is
    one. What opens nothing is taken out, by whole words, and so is the
    ``tokens`` a limit of a rate counts, but for named ones. The last word left
    that names a credential says so, unless the name ends in one that says a
    number, a time or a choice."""
    written = name.strip().replace("_", "-")
    if written.lower() in NAMED_WHOLE:
        return True
    cut = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "-", written)
    return names_one(cut) or names_one(re.sub(r"(?<=[A-Z]{2})(?=[A-Z][a-z])", "-", cut))


def names_one(written: str) -> bool:
    """Whether a word of ``written``, a header's name cut into its words, says
    that its value is a credential."""
    cut = written.lower()
    words = "-".join(word for word in cut.split("-") if word != "")
    if re.search(r"(?<![^-])authorizations?(?![^-])", words):
        return True
    counts = re.search(r"rate-?limit", cut) is not None
    taken = [
        (match.start(), match.start() + len(key))
        for key in LISTS["OPEN_KEYS"]
        for match in re.finditer(rf"(?<![^-])(?={key}(?![^-]))", words)
    ]
    behind = None
    for match in re.finditer(r"[^-]+", words):
        word = match[0]
        one = re.sub(r"[0-9]+$", "", word).removesuffix("s")
        named = _names.names_a_key(word) or one in LISTS["WORDS"]
        front = re.search(r"[^-]+-$", words[: match.start()])
        if counts and word == "tokens" and not (front and _names.is_a_key_name(front[0] + word)):
            named = False
        if named and not any(start <= match.start() < end for start, end in taken):
            behind = words[match.end() :]
    ends = "|".join(LISTS["OPEN_ENDS"])
    last = "|".join(LISTS["OPEN_WORDS"])
    return behind is not None and re.search(rf"-(?:{last})(?:-(?:{ends}))?$", behind) is None


def fronted(text: str) -> str:
    """``text`` with what stands in front of the name in it withheld: up to the
    last ``:`` or ``=`` there, or all of it where a word of it holds letters
    and digits and is no version."""
    parts = re.split(r"([-_.:=])", text)
    names = next((at for at in range(0, len(parts), 2) if announces(parts[at])), 0)
    front, rest = "".join(parts[:names]), "".join(parts[names:])
    if any(re.search(r"[0-9]", word) and not re.fullmatch(r"[vV]?[0-9]+", word) for word in parts[:names:2]):
        return REDACTED + front[-1] + rest
    return re.sub(r"\A.*(?=[:=])", REDACTED, front, count=1, flags=re.DOTALL) + rest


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
            return (REDACTED, False) if whole != text else (fronted(text), True)
        front = "".join(parts[: ends + 2])
        return REDACTED if reads_as_key(front) else fronted(front) + REDACTED, announces(parts[-1])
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
    it is one, or a path with a query, and so is each URL in it, and each query
    with a parameter, between white space, quotes and angles."""
    addressed = re.match(r"[A-Za-z][A-Za-z0-9+.-]*://|/[^?]*\?", value) is not None
    if addressed and re.search(r"\s", value) is None:
        return url(value)
    return re.sub(r"[^\s\"'<>]+", lambda word: url(word[0]) if re.search(r"://|\?.*=", word[0]) else word[0], value)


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
    assert set(expected["ok"]) == {True, False}


def test_a_parameter_whose_escapes_are_no_utf_8_is_withheld() -> None:
    shown = str(SecretHeader("link", "<https://a.example/>; title*=%FF"))
    assert shown == f"link: <https://a.example/>; title*={REDACTED}"


def test_a_sub_protocol_that_opens_with_a_sign_keeps_it() -> None:
    assert str(SecretHeader("Sec-WebSocket-Protocol", ":token")) == f"Sec-WebSocket-Protocol: {REDACTED}:token"


@pytest.mark.parametrize(
    ("front", "withheld"),
    [
        ("", True),
        (".", True),
        ("a", False),
        (".a", False),
        (".a_", True),
        ("a_b_c-", True),
        ("_a_b-", True),
        ("a_b_c_d-", False),
        ("a_bc_d_e-", False),
        ("_a_b_c-", False),
        ("\\n", True),
        ("%3D", True),
    ],
)
def test_a_token_is_found_behind_a_name_of_three_words_at_the_most(front: str, withheld: bool) -> None:
    # Of one letter, so that no scanner reads it as a real one.
    token = f"eyJ{'a' * 11}.eyJ.a"
    assert jwt_in(f"{front}{token}", 0) == ((len(front), len(front) + len(token)) if withheld else None)


def test_each_static_question_is_asked_of_a_header_too() -> None:
    header = SecretHeader("X-Note", "a")
    assert header.withholds("X-Api-Key")
    assert header.shown([header]) == ["X-Note: a"]
