"""What the classes of a policy hold to: none that is a value is changed, one
that was refused says that it is not made, and a setting is named."""

from __future__ import annotations

import pytest

from lunarlight import egress
from lunarlight.egress import Dialed, Egress, Opened
from lunarlight.secret import SecretText
from lunarlight_testing import by_name, unchanging, unmade


@pytest.mark.parametrize(
    "held",
    [
        Dialed("api.example", None),
        Opened(SecretText(["wss://api.example/"]), None),
    ],
    ids=lambda held: type(held).__name__,
)
def test_a_value_is_not_changed(held: object) -> None:
    assert unchanging(held)


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(egress) == {"Opened": "Opened(not made)"}


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Egress) == {"hosts", "one_label", "outward", "own", "special_use"}
    assert by_name(Egress.dialing) == {"cleartext", "held", "tls", "writes"}
    assert by_name(Egress.opening) == {"cleartext", "headers", "held"}
