"""Every vector of ``vectors/secret/``, whose shapes are written at the head
of the crate's ``tests/vectors.rs``, and the constants of its
``tables.json``. A case's kind is told by its first directory."""

from __future__ import annotations

import itertools
import re
from collections.abc import Callable
from datetime import datetime
from typing import Any

import pytest

from lunarlight import secret
from lunarlight.secret import (
    REDACTED,
    Bound,
    BoundError,
    Secret,
    SecretText,
    Withholder,
    _unicode,
    excerpt,
    is_secret,
    login,
    path_without_credentials,
    redaction,
    withheld,
    withheld_by,
    withheld_text,
    without_credentials,
    without_query,
    without_secrets,
)
from lunarlight_testing import answer_every, shared, tables, vector

WORDED = Withholder.of("(set, not shown)")


def fields(given: dict[str, Any], *names: str) -> list[Any]:
    """The values of ``given`` under ``names``, refusing a key the runner
    does not know, as the crate's runner refuses one."""
    unknown = set(given) - set(names)
    if unknown:
        raise AssertionError(f"does not know how to answer {sorted(unknown)}")
    return [given.get(name) for name in names]


def shown_of(text: str) -> dict[str, int]:
    """How much is shown of a long ``text``: as the path of a URL, as a path
    and as lines of prose."""
    return {
        "address": len(SecretText.of(f"https://a/{text}").without_credentials()),
        "path": len(path_without_credentials(text)),
        "withheld": len(withheld_text(text)),
    }


def answered(line: str) -> dict[str, Any]:
    """Every answer a vector of ``withheld/`` holds for ``line``."""
    assert WORDED is not None
    found = login(line)
    return {
        "withheld": withheld(line),
        "text": withheld_text(line),
        "query": without_query(line),
        "credentials": without_credentials(line),
        "none": withheld_by(line, lambda _: False),
        "all": withheld_by(line, lambda _: True),
        "secret": is_secret(line),
        "login": None if found is None else [found.scheme, found.expose_login(), found.rest],
        "worded": WORDED.withheld_text(line),
        "marker": Withholder.of(line) is not None,
    }


def taken_out(given: dict[str, Any]) -> str:
    """The text of a vector of ``without-secrets/`` with its secrets taken
    out."""
    text, secrets, named = fields(given, "text", "secrets", "named")
    assert isinstance(named, bool)
    known = []
    for one in secrets:
        value, name = fields(one, "value", "name")
        known.append(Secret(value, name))
    return without_secrets(text, known, lambda held: held.redacted() if named else REDACTED)


def expired(given: dict[str, Any]) -> dict[str, bool]:
    """Whether a secret issued until the input's ``expires``, or for no
    time where that is ``None``, has expired at its ``at``."""
    expires, at = fields(given, "expires", "at")
    secret = Secret.named("TOKEN", "hunter2")
    held = secret if expires is None else secret.with_expires(datetime.fromisoformat(expires))
    return {"expired": held.expired_at(datetime.fromisoformat(at))}


def bound_read(given: dict[str, Any]) -> dict[str, Any]:
    """The hosts of a vector of ``bound/read/`` in the form they are
    matched in, or the refusal of the entry that is no host."""
    (hosts,) = fields(given, "hosts")
    try:
        return {"ok": list(Bound(hosts).hosts)}
    except BoundError as refused:
        return {"error": refused.kind, "place": refused.place, "reason": refused.reason.value, "at": refused.at}


def bound_in_turn(held: Secret, bindings: list[dict[str, Any]]) -> Secret:
    """``held`` bound in turn to each of ``bindings``, a ``{ "hosts",
    "plain" }`` as a vector writes one."""
    for binding in bindings:
        hosts, plain = fields(binding, "hosts", "plain")
        assert isinstance(plain, bool)
        listed = Bound(hosts)
        held = held.bound_to(listed.over_plain() if plain else listed)
    return held


def piece(given: dict[str, Any]) -> str | Secret:
    """One piece of the text of a vector of ``whole/`` or ``address/``."""
    if "plain" in given:
        (plain,) = fields(given, "plain")
        assert isinstance(plain, str)
        return plain
    value, name, bound = fields(given, "value", "name", "bound")
    return bound_in_turn(Secret(value, name), bound or [])


def whole(given: dict[str, Any]) -> dict[str, Any]:
    """The secret the text of a vector of ``whole/`` is as a whole, or, with
    ``derived``, the one of that value made from it, and whether any
    rendering of it shows its value."""
    pieces, derived = fields(given, "pieces", "derived")
    text = SecretText([piece(one) for one in pieces])
    held = text.whole() if derived is None else text.derived(derived)
    bound = held.bound
    return {
        "value": held.expose(),
        "name": held.name,
        "bound": None if bound is None else {"hosts": list(bound.hosts), "plain": bound.takes_plain},
        "printed": held.expose() in f"{held} {held!r}",
    }


def bound_sent(given: dict[str, Any]) -> dict[str, Any]:
    """Why the secret of a vector of ``bound/sent/``, bound in turn to each
    of its bindings, is not sent to its host, and whether any rendering of
    the secret, of what a request keeps of it or of the refusal shows its
    value. With ``derived``, it is the secret ``derived`` makes from that
    one, its value the value followed by ``-derived``, that is asked and
    shown."""
    bound, name, value, derived, host, secure = fields(given, "bound", "name", "value", "derived", "host", "secure")
    assert isinstance(secure, bool)
    held = bound_in_turn(Secret(value, name), bound)
    if derived is True:
        held = held.derived(f"{value}-derived")
    refused = held.misdirected(host, secure)
    shown = [f"{held} {held!r} {held.bound!r} {held.carried()!r}", "" if refused is None else f"{refused} {refused!r}"]
    told = None if refused is None else {"kind": refused.kind, "secret": refused.secret, "host": refused.host}
    return {"ok": {"refused": told, "printed": any(value in one for one in shown)}}


BOUND = {"read": bound_read, "sent": bound_sent}
"""What answers each kind of case below ``bound/``, by its second
directory."""


STRICT = Withholder().strict()


def strictly(line: str) -> dict[str, Any]:
    """Every answer a vector of ``strict/`` holds for ``line``."""
    assert WORDED is not None
    return {
        "withheld": STRICT.withheld(line),
        "all": STRICT.withheld_by(line, lambda _: True),
        "credentials": STRICT.without_credentials(line),
        "path": STRICT.path_without_credentials(line),
        "worded": WORDED.strict().withheld_text(line),
    }


def answer(case: str, given: dict[str, Any]) -> Any:
    """What this package answers for the input of ``case``."""
    kind, _, rest = case.partition("/")
    if kind == "bound":
        answers = BOUND.get(rest.split("/")[0])
        if answers is None:
            raise AssertionError(f"{case}: no such kind of case")
        return answers(given)
    if kind == "setting":
        (name,) = fields(given, "name")
        return {"ok": {"secret": is_secret(name)}}
    if kind == "withheld":
        (lines,) = fields(given, "lines")
        return {"ok": [answered(line) for line in lines]}
    if kind == "strict":
        (lines,) = fields(given, "strict")
        return {"ok": [strictly(line) for line in lines]}
    if kind == "excerpt":
        said, most = fields(given, "said", "most")
        return {"ok": excerpt(said, most)}
    if kind == "without-secrets":
        return {"ok": taken_out(given)}
    if kind == "whole":
        return {"ok": whole(given)}
    if kind == "address":
        (pieces,) = fields(given, "address")
        return {"ok": SecretText([piece(one) for one in pieces]).without_credentials()}
    if kind == "path":
        (path,) = fields(given, "path")
        return {"ok": path_without_credentials(path)}
    if kind == "drawn":
        (texts,) = fields(given, "texts")
        return {
            "ok": [
                {"address": SecretText.of(text).without_credentials(), "path": path_without_credentials(text)}
                for text in texts
            ]
        }
    if kind == "repeated":
        pieces, front, size = fields(given, "repeated", "front", "bytes")
        long = [(piece * (size // len(piece)), front * size) for piece in pieces]
        return {"ok": [{"alone": shown_of(alone), "behind": shown_of(word + alone)} for alone, word in long]}
    if kind == "redaction":
        (name,) = fields(given, "redaction")
        return {"ok": redaction(name)}
    if kind == "expired":
        return {"ok": expired(given)}
    if kind == "same":
        held, presented = fields(given, "held", "presented")
        return {"ok": {"matches": Secret(held).matches(presented)}}
    raise AssertionError(f"{case}: no such kind of case")


def test_every_vector_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, text = case_text
        given, expected = vector(text, "secret", case)
        return expected, answer(case, given)

    assert answer_every(((case, (case, text)) for case, text in shared("secret")), one) > 0


def test_an_input_the_runner_does_not_know_is_refused() -> None:
    with pytest.raises(AssertionError, match="does not know how to answer"):
        answer("setting/a", {"name": "a", "more": 1})
    with pytest.raises(AssertionError, match="no such kind of case"):
        answer("guess/a", {})
    with pytest.raises(AssertionError, match="bound/guess/a: no such kind of case"):
        answer("bound/guess/a", {})
    with pytest.raises(AssertionError, match="no such kind of case"):
        answer("bound", {})
    with pytest.raises(AssertionError, match="does not know how to answer"):
        answer("bound/read/a", {"hosts": [], "more": 1})
    with pytest.raises(AssertionError, match="does not know how to answer"):
        answer("bound/sent/a", {"bound": [{"hosts": [], "plain": False, "more": 1}], "value": "v", "secure": True})


def test_the_constants_are_the_crates() -> None:
    held = tables("secret")
    assert held["REDACTED"] == secret.REDACTED
    assert held["NAMED"] == secret.NAMED
    assert held["REDACTED_PREFIX"] == secret.REDACTED_PREFIX
    assert held["STAND_IN"] == secret.STAND_IN
    assert list(secret.CREDENTIAL_WORDS) == held["CREDENTIAL_WORDS"]
    assert list(secret.ACCOUNT_WORDS) == held["ACCOUNT_WORDS"]
    assert list(secret.WHOLE_WORDS) == held["WHOLE_WORDS"]
    assert list(secret.SECRET_HEADERS) == held["SECRET_HEADERS"]
    assert held["KEY_LENGTH"] == secret.KEY_LENGTH
    assert held["JWT"] == secret.JWT


def test_the_jwt_pattern_finds_what_the_withholder_finds() -> None:
    """Every text of up to four of the crate's pieces of a token is taken
    out by the withholder exactly where Python's own reading of the pattern
    finds a token, so the rule it reads and the pattern it hands out are
    one."""
    pieces = tables("secret")["JWT_PIECES"]
    pattern = re.compile(secret.JWT)
    withholder = Withholder.of("#")
    assert withholder is not None
    for count in range(1, 5):
        for parts in itertools.product(pieces, repeat=count):
            text = "".join(parts)
            found = pattern.sub(lambda match: match.group(0)[: match.start(1) - match.start(0)] + "#", text)
            assert withholder._without_tokens(text) == found, text


def held_ranges(holds: Callable[[str], bool]) -> list[str]:
    """The ranges of the code points ``holds`` takes, each written as the
    crate writes one: ``FIRST..LAST`` in hexadecimal."""
    ranges: list[list[int]] = []
    for point in range(0x110000):
        if not holds(chr(point)):
            continue
        if ranges and ranges[-1][1] + 1 == point:
            ranges[-1][1] = point
        else:
            ranges.append([point, point])
    return [f"{first:04X}..{last:04X}" for first, last in ranges]


@pytest.mark.parametrize(
    ("table", "holds"),
    [
        ("ALPHABETIC", _unicode.is_alphabetic),
        ("LOWERCASE", _unicode.is_lowercase),
        ("NUMERIC", _unicode.is_numeric),
        ("WHITE_SPACE", _unicode.is_white),
    ],
)
def test_every_code_point_is_read_as_the_crate_reads_it(table: str, holds: Callable[[str], bool]) -> None:
    """Every code point is alphabetic, lowercase, a number and white space
    exactly where the crate's Rust says, whatever Unicode the Python that
    runs this knows."""
    assert held_ranges(holds) == tables("secret")[table]


def test_the_tables_are_of_the_crates_unicode() -> None:
    assert tables("secret")["UNICODE_VERSION"] == _unicode.UNICODE_VERSION
