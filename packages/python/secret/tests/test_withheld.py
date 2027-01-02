"""A line is withheld as the crate withholds it, where the vectors leave a
case out."""

from __future__ import annotations

import itertools

import pytest

from lunarlight.secret import REDACTED, Withholder, excerpt, withheld


@pytest.mark.parametrize(
    ("line", "shown"),
    [
        ("password: correct horse battery staple", f"password: {REDACTED}"),
        ("passphrase=correct horse battery", f"passphrase= {REDACTED}"),
        ("tokens: two words", f"tokens: {REDACTED}"),
    ],
)
def test_a_passphrase_under_a_credentials_name_in_small_letters_is_withheld_whole(line: str, shown: str) -> None:
    assert withheld(line) == shown


@pytest.mark.parametrize(
    "line",
    [
        "Password: the account is locked until tomorrow",
        "Secret: the vault answered nothing",
        "session: the cookie had expired",
        "passwordless: the link was sent",
    ],
)
def test_a_sentence_after_a_name_keeps_its_words(line: str) -> None:
    assert withheld(line) == line


def test_a_word_that_runs_past_what_is_read_is_withheld_where_the_excerpt_reaches_it() -> None:
    # A JWT is known by the `.` after its claims, which is past what is read.
    token = f"eyJhbGciOiJIUzI1NiJ9.eyJ{'x' * 1100}.c2lnbmF0dXJl"
    assert excerpt(f"refused {token}", 256) == f"refused {REDACTED}"
    assert excerpt(f"refused {token}", 5) == "refus"
    assert excerpt("z" * 2000, 300) == REDACTED
    worded = Withholder.of("(set, not shown)")
    assert worded is not None
    assert worded.excerpt("z" * 2000, 300) == "(set, not shown)"


@pytest.mark.parametrize("space", [" ", "\u3000"])
def test_a_text_whose_read_ends_in_white_space_keeps_its_last_word(space: str) -> None:
    read = f"refused https://ana:{'x' * 986}@host.example and{space}"
    assert len(read) == 1024
    # A line with a credential in it is written again without the space at its end.
    assert excerpt(f"{read}tail", 256) == f"refused https://{REDACTED}@host.example and"


@pytest.mark.parametrize(("most", "ahead"), [(40, 1024), (256, 1024), (257, 1028), (300, 1200)])
def test_an_excerpt_reads_four_times_as_far_and_1024_characters_at_the_least(most: int, ahead: int) -> None:
    # The space after the address is the last character read, or the first not.
    around = len("refused https://ana:@host.example ")
    read = f"refused https://ana:{'x' * (ahead - around)}@host.example tail"
    assert excerpt(read, most).rstrip() == f"refused https://{REDACTED}@host.example"[:most]
    unread = f"refused https://ana:{'x' * (ahead - around + 1)}@host.example tail"
    assert excerpt(unread, most) == f"refused {REDACTED}"


def test_a_text_read_whole_keeps_its_last_word() -> None:
    ended = f"refused https://ana:{'x' * 900}@host.example tail"
    assert excerpt(ended, 256) == f"refused https://{REDACTED}@host.example tail"


TOKEN = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl"


@pytest.mark.parametrize(
    ("line", "shown"),
    [
        (f"cookie session-{TOKEN}", f"cookie session-{REDACTED}"),
        (f"my_app-session_{TOKEN}", f"my_app-session_{REDACTED}"),
        (f"a_b-c_d-{TOKEN}", f"a_b-c_d-{TOKEN}"),
        ("{\\u0022jwt\\u0022:\\u0022" + TOKEN + "\\u0022}", "{\\u0022jwt\\u0022:\\u0022" + REDACTED + "\\u0022}"),
        (f"\\u002{TOKEN}", f"\\u002{TOKEN}"),
        (f"x1234{TOKEN}", f"x1234{TOKEN}"),
    ],
)
def test_a_jwt_behind_a_glued_name_or_a_json_escape_is_withheld(line: str, shown: str) -> None:
    assert withheld(line) == shown


def test_starts_of_a_token_glued_one_to_the_next_are_read_once() -> None:
    glued = "-eyJ_eyJ" * 25_000
    assert withheld(glued) == glued
    named = "a-eyJhbGciOiIifQ" * 12_500 + ".eyJ"
    assert withheld(named) == named


def test_a_strict_reading_withholds_what_only_may_be_a_credential() -> None:
    plain = Withholder()
    strict = plain.strict()
    assert [plain.is_strict, strict.is_strict, strict.strict().is_strict] == [False, True, True]
    assert plain.path_without_credentials("/rsskey/x") == "/rsskey/x"
    assert strict.path_without_credentials("/rsskey/x") == "/rsskey/[REDACTED]"
    assert strict.withheld("at a1a1a1a1a1a1a1a1a1a1 or abcdefghijklmnopqrstuvwxyz") == (
        "at [REDACTED] or abcdefghijklmnopqrstuvwxyz"
    )


def test_what_the_rules_withhold_a_strict_reading_withholds_too() -> None:
    parts = ["monkey", "deploy-token", "token", "x", "commit", "", "auth", "4f3c2b1a4f3c2b1a4f3c", "0123456789" * 4]
    plain = Withholder()
    strict = plain.strict()
    for four in itertools.product(parts, repeat=4):
        path = f"/{'/'.join(four)}"
        shown = plain.path_without_credentials(path).split("/")
        more = strict.path_without_credentials(path).split("/")
        assert len(shown) == len(more), path
        assert all(part in (REDACTED, held) for part, held in zip(more, shown, strict=True)), path


def test_a_withholder_says_its_marker() -> None:
    assert Withholder().marker == REDACTED
    named = Withholder.of("(set)")
    assert named is not None
    assert named.marker == "(set)"


@pytest.mark.parametrize(("most", "raised"), [(True, TypeError), ("4", TypeError), (1.5, TypeError), (-1, ValueError)])
def test_the_most_characters_of_an_excerpt_is_a_count(most: int, raised: type[Exception]) -> None:
    with pytest.raises(raised, match="the most characters of an excerpt"):
        excerpt("a", most)


@pytest.mark.parametrize(
    ("line", "shown"),
    [
        ("password: hid", "password: hidden"),
        ("refused: api_key=h", "refused: api_key=hidden"),
        ("password: hidden", "password: hidden"),
    ],
)
def test_a_front_of_a_projects_own_marker_is_a_value(line: str, shown: str) -> None:
    hidden = Withholder.of("hidden")
    assert hidden is not None
    assert hidden.withheld(line) == shown
