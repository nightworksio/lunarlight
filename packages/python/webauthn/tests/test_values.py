"""What was refused while it was made says that it is not made."""

from __future__ import annotations

from lunarlight import webauthn
from lunarlight_testing import unmade


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(webauthn) == {"RelyingParty": "RelyingParty(not made)"}
