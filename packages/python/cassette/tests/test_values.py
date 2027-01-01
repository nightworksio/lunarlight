"""What the classes of a cassette hold to: none that is a value is changed, one
that was refused says that it is not made, and a setting is named."""

from __future__ import annotations

import pytest

from lunarlight import cassette
from lunarlight.cassette import (
    Answered,
    Asked,
    Body,
    Cassette,
    Exchange,
    Matching,
    Recorder,
    Renumbering,
    Replay,
    Request,
    Response,
    Scrub,
    Unanswered,
)
from lunarlight_testing import by_name, unchanging, unmade

BODY = Body(b"ok")
ASKED = Asked("GET", "https://api.example/", (), BODY)


@pytest.mark.parametrize(
    "held",
    [
        BODY,
        ASKED,
        Answered(200, (), BODY),
        Exchange(ASKED, None, "refused", None),
        Renumbering(fewest=1, most=6, first=1),
        Scrub(),
        Request("GET", "https://api.example/"),
        Response(200),
        Matching(),
    ],
    ids=lambda held: type(held).__name__,
)
def test_a_value_is_not_changed(held: object) -> None:
    assert unchanging(held)


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(cassette) == {
        "Answered": "Answered(not made)",
        "Asked": "Asked(not made)",
        "Body": "Body(not made)",
        "Request": "Request(not made)",
        "Response": "Response(not made)",
    }


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Cassette) == {"most_bytes"}
    assert by_name(Matching) == {"headers", "paths", "query"}
    assert by_name(Recorder) == {"clock", "naming", "scrub", "timing"}
    assert by_name(Renumbering) == {"fewest", "first", "most"}
    assert by_name(Replay) == {"in_order", "matching", "repeating", "strays_answered"}
    assert by_name(Scrub) == {"at_most", "keeping", "keys", "knowing", "renumbering", "replacing", "shapes", "showing"}


def test_a_body_is_shown_by_its_length_and_what_became_of_it() -> None:
    assert repr(BODY) == "Body(held=<2 bytes>, scrubbed=False, omitted=None)"
    assert repr(Body(None, omitted="secret")) == "Body(held=None, scrubbed=False, omitted='secret')"
    assert repr(Response(200, body=None)) == "Response(200, headers=[], body=None)"


def test_a_request_goes_unanswered_in_the_client_s_words_or_by_its_kind() -> None:
    assert str(Unanswered("refused")) == "the request went unanswered: refused"
    assert str(Unanswered("refused", "nobody listens")) == "nobody listens"
