"""What the classes of a binding hold to: none that is a value is changed, and one
that was refused says that it is not made."""

from __future__ import annotations

import pytest

from lunarlight import secret
from lunarlight.secret import Bound, Carried, Misdirected, MisdirectedKind
from lunarlight_testing import unchanging, unmade


@pytest.mark.parametrize(
    "held",
    [
        Misdirected(MisdirectedKind.HOSTLESS, None, None),
        Carried("API_TOKEN", Bound()),
    ],
    ids=lambda held: type(held).__name__,
)
def test_a_value_is_not_changed(held: object) -> None:
    assert unchanging(held)


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(secret) == {"Bound": "Bound(not made)"}


def test_a_binding_is_equal_to_one_of_the_same_hosts_over_the_same() -> None:
    first, second = Bound(["a.example"]), Bound(["b.example"])
    assert first == Bound(["A.example"])
    assert first.over_plain() == Bound(["a.example"]).over_plain()
    for one, other in [(first, second), (first, first.over_plain())]:
        assert one != other
        assert other != one
