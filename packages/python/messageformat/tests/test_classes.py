"""What the classes are beside the vectors: each made by reading alone, a
number a value, and what is none refused by its kind."""

from __future__ import annotations

from collections.abc import Callable

import pytest

from lunarlight import messageformat
from lunarlight.messageformat import Formatter, Message, Number, PluralForms, PluralRules, Unreadable
from lunarlight_testing import unmade


@pytest.mark.parametrize("made", [Message, PluralRules, PluralForms])
def test_each_is_made_by_its_factories_alone(made: Callable[[], object]) -> None:
    with pytest.raises(TypeError, match=r"(read|made) with "):
        made()


def test_a_number_is_a_value_of_its_text() -> None:
    assert {Number("1.0"), Number("1.0")} == {Number("1.0")}
    assert Number("1") != Number("2")
    assert Number("2") != Number("1")
    assert Number("1") != "1"


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(messageformat) == {"Number": "Number(not made)", "PluralForms": "PluralForms(not made)"}


def test_a_bool_is_neither_a_number_nor_a_count() -> None:
    rules = PluralRules.cardinal("en")
    forms = PluralForms.parse("nplurals=2; plural=n!=1;")
    with pytest.raises(TypeError, match="a bool is no number"):
        rules.category(True)
    with pytest.raises(TypeError, match="a bool is no count"):
        forms.evaluate(True)


def test_a_float_is_read_by_its_shortest_text() -> None:
    assert PluralRules.cardinal("en").category(1.5) == "other"


def test_the_categories_are_told_with_their_rules() -> None:
    assert list(PluralRules.cardinal("en").categories()) == ["one", "other"]
    assert PluralForms.parse("nplurals=2; plural=n!=1;").nplurals == 2


_LONG = "a" * 9
"""A subtag longer than one may be."""


@pytest.mark.parametrize(
    "call",
    [
        lambda: Message.parse("Hello").check(_LONG),
        lambda: Formatter(_LONG).format(Message.parse("Hello")),
        lambda: PluralRules.cardinal(_LONG),
        lambda: PluralRules.cardinal("en").category("many"),
        lambda: PluralRules.cardinal("en").category(float("nan")),
        lambda: Formatter("en").format(Message.parse("{$x}", "mf2"), {"x": float("inf")}),
        lambda: PluralForms.parse("nplurals=2; plural=n!=1;").categories(_LONG),
    ],
)
def test_what_is_no_locale_and_no_number_is_refused(call: Callable[[], object]) -> None:
    with pytest.raises(ValueError, match=r".") as refused:
        call()
    assert not isinstance(refused.value, Unreadable)
