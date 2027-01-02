"""What a session says beside the vectors: an id drawn is a secret that
shows nothing of itself, and what a request written wrong is refused with."""

from __future__ import annotations

import pytest

from lunarlight.secret import Secret
from lunarlight.session import Sent, SessionError, check, draw, key

OWN = ["https://notes.example"]


def test_an_id_drawn_is_a_secret_keyed_by_its_hash() -> None:
    drawn = draw(bytes(32))
    assert drawn.id.expose() == "A" * 43
    assert "A" * 43 not in repr(drawn)
    assert key(drawn.id) == drawn.key


def test_a_form_token_decides_where_the_browser_says_neither() -> None:
    token = Secret("a-form-token")
    assert check(OWN, "POST", None, None, (token, Secret("a-form-token"))) is Sent.UNSAID
    with pytest.raises(SessionError) as refused:
        check(OWN, "POST", None, None, (token, None))
    assert refused.value.kind == "form_token"


def test_what_is_written_wrong_is_refused() -> None:
    with pytest.raises(SessionError) as refused:
        draw(bytes(31))
    assert refused.value.kind == "unrandom"
    with pytest.raises(SessionError) as origin:
        check(["ftp://notes.example"], "POST", None, None)
    assert origin.value.kind == "bad_origin"
