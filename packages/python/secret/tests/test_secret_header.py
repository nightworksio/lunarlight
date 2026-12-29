"""Every vector of ``vectors/http/credential/`` below a directory, answered
by :class:`SecretHeader`, and the lists it reads a header's name by, which
are ``lunarlight-http``'s. A case's kind is told by its second directory:

- ``drawn``: each of ``texts`` shown as the value of the header ``name``;
- ``header``: the header ``name`` with ``value``, and after it the secret
  ``credential`` where there is one, named ``named``;
- ``lines``: the header ``name`` once for each of ``lines``, shown together;
- ``names``: whether each of ``texts`` withholds its value.
"""

from __future__ import annotations

import pickle
from typing import Any

import pytest

from lunarlight.secret import Secret, SecretHeader, SecretText, _headers
from lunarlight_testing import answer_every, read, tables, vector

KINDS = {
    "drawn": {"name", "texts"},
    "header": {"name", "value", "credential", "named"},
    "lines": {"name", "lines"},
    "names": {"texts"},
}
"""What each kind of case is given, and nothing else."""


def shown(name: str, value: SecretText) -> str:
    """What is shown after the name of a header."""
    return SecretHeader(name, value).redacted().removeprefix(f"{name}: ")


def answer(case: str, given: dict[str, Any]) -> Any:
    kind = case.split("/")[1]
    if kind not in KINDS:
        raise AssertionError(f"{case}: no such kind of case")
    unknown = set(given) - KINDS[kind]
    if unknown:
        raise AssertionError(f"{case}: does not know how to answer {sorted(unknown)}")
    if kind == "drawn":
        return [shown(given["name"], SecretText.of(text)) for text in given["texts"]]
    if kind == "header":
        value = SecretText.of(given["value"])
        if given.get("credential") is not None:
            value = value.and_secret(Secret(given["credential"], given.get("named")))
        return shown(given["name"], value)
    if kind == "lines":
        name = given["name"]
        lines = SecretHeader.shown([SecretHeader(name, line) for line in given["lines"]])
        return [line.removeprefix(f"{name}: ") for line in lines]
    return [SecretHeader.withholds(text) for text in given["texts"]]


def test_every_vector_of_a_credential_s_header_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, text = case_text
        given, expected = vector(text, "http", case)
        return expected, {"ok": answer(case, given)}

    cases = [(case, (case, text)) for case, text in read("http") if case.count("/") == 2]
    cases = [(case, held) for case, held in cases if case.startswith("credential/")]
    assert answer_every(cases, one) > 230
    assert {case.split("/")[1] for case, _ in cases} == set(KINDS)


def test_an_input_the_runner_does_not_know_is_refused() -> None:
    with pytest.raises(AssertionError, match="no such kind of case"):
        answer("credential/guess/a", {})
    with pytest.raises(AssertionError, match="does not know how to answer"):
        answer("credential/names/a", {"texts": [], "more": 1})


@pytest.mark.parametrize(
    ("key", "own"),
    [
        ("ADDRESSES", _headers.ADDRESSES),
        ("ADDRESS_LAST_WORDS", _headers.ADDRESS_LAST_WORDS),
        ("HEADERS", _headers.HEADERS),
        ("NAMED", _headers.NAMED_HEADERS),
        ("OPEN_ENDS", _headers.OPEN_ENDS),
        ("OPEN_KEYS", _headers.OPEN_KEYS),
        ("OPEN_WORDS", _headers.OPEN_WORDS),
        ("PROTOCOL_NAMES", _headers.PROTOCOL_NAMES),
        ("SCHEMES", _headers.SCHEMES),
        ("WORDS", _headers.WORDS),
    ],
)
def test_the_lists_a_name_is_read_by_are_the_crates(key: str, own: tuple[str, ...]) -> None:
    assert list(own) == tables("http")["WITHHELD"][key]


def test_every_list_of_the_crate_is_read() -> None:
    assert set(tables("http")["WITHHELD"]) == {
        "ADDRESSES",
        "ADDRESS_LAST_WORDS",
        "HEADERS",
        "NAMED",
        "OPEN_ENDS",
        "OPEN_KEYS",
        "OPEN_WORDS",
        "PROTOCOL_NAMES",
        "SCHEMES",
        "WORDS",
    }


def test_a_header_shows_its_name_and_its_value_without_its_credentials() -> None:
    key = Secret.named("API_KEY", "hunter2-hunter2")
    header = SecretHeader("Authorization", SecretText.of("Bearer ").and_secret(key))
    assert header.name == "Authorization"
    assert header.value.expose() == "Bearer hunter2-hunter2"
    for one in (str(header), repr(header), f"{header}", header.redacted()):
        assert one == "Authorization: Bearer [REDACTED:API_KEY]"
    assert str(SecretHeader("Authorization", "Bearer hunter2-hunter2")) == "Authorization: Bearer [REDACTED]"
    assert str(SecretHeader("X-Note", key)) == "X-Note: [REDACTED:API_KEY]"
    assert str(SecretHeader("X-Note", "plain")) == "X-Note: plain"


def test_the_lines_of_a_header_are_read_as_one_list() -> None:
    lines = [SecretHeader("Sec-WebSocket-Protocol", "access_token"), SecretHeader("Sec-WebSocket-Protocol", "given")]
    assert SecretHeader.shown(lines) == [
        "Sec-WebSocket-Protocol: access_token",
        "Sec-WebSocket-Protocol: [REDACTED]",
    ]
    # Shown alone, each line is read from the start of a list.
    assert [str(line) for line in lines] == ["Sec-WebSocket-Protocol: access_token", "Sec-WebSocket-Protocol: given"]


def test_tokens_a_limit_counts_are_named_only_by_the_word_in_front_of_them() -> None:
    # The word in front of the first is none, not the last of the name.
    assert not SecretHeader.withholds("Tokens-RateLimit-Access")
    assert SecretHeader.withholds("X-RateLimit-Access-Tokens")


def test_a_header_is_made_of_a_name_and_a_value_and_is_not_changed() -> None:
    header = SecretHeader("Cookie", "session=hunter2")
    with pytest.raises(TypeError, match=r"^a header's name is a str$"):
        SecretHeader(1, "a")  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        SecretHeader("a", 1)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match=r"^a header's name is a str$"):
        SecretHeader.withholds(1)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match=r"^what is shown as a header is a SecretHeader$"):
        SecretHeader.shown(["Cookie: a"])  # type: ignore[list-item]
    with pytest.raises(AttributeError):
        header._name = "Accept"
    with pytest.raises(AttributeError):
        del header._value
    with pytest.raises(TypeError):
        type("Extended", (SecretHeader,), {})
    with pytest.raises(TypeError):
        pickle.dumps(header)
    assert str(header) == "Cookie: session=[REDACTED]"
