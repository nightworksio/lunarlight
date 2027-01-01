"""What was refused while it was made says that it is not made."""

from __future__ import annotations

from lunarlight import token
from lunarlight_testing import unmade


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(token) == {"Codes": "Codes(not made)", "Totp": "Totp(not made)"}
