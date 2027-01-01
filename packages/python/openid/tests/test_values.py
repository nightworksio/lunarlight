"""What the classes of a token hold to: rules are not changed, a token that was
not made says so, and a rule is named."""

from __future__ import annotations

from lunarlight import openid
from lunarlight.openid import Rules, check, screen
from lunarlight_testing import by_name, unchanging, unmade


def test_rules_are_not_changed() -> None:
    assert unchanging(Rules(issuers=[], audiences=[]))


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(openid) == {"IdToken": "IdToken(not made)"}


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Rules) == {
        "access_token",
        "algorithms",
        "audiences",
        "claims",
        "code",
        "fewest_rsa_bits",
        "issuers",
        "leeway",
        "lifetime",
        "max_age",
        "nonce",
        "party",
        "profile",
        "require_hashes",
    }
    assert by_name(check) == {"clock", "jwks", "rules"}
    assert by_name(screen) == {"clock", "rules"}
