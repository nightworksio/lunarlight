"""What the classes of a delivery hold to: one that was not made says so, and what
a check is handed is named."""

from __future__ import annotations

from lunarlight import webhook
from lunarlight.webhook import check_bot_framework, sign, verify, verify_token
from lunarlight_testing import by_name, unmade


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(webhook) == {"Scheme": "Scheme(not made)", "Verified": "Verified(not made)"}


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(check_bot_framework) == {"app_id", "channel", "clock", "cloud", "headers", "jwks"}
    assert by_name(sign) == {"at", "body", "id", "key", "method", "scheme", "url", "vendor"}
    assert by_name(verify) == {
        "body",
        "clock",
        "headers",
        "keys",
        "method",
        "most_signatures",
        "scheme",
        "tolerance",
        "url",
        "vendor",
    }
    assert by_name(verify_token) == {"audience", "clock", "email", "headers", "issuers", "jwks"}
