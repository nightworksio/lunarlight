"""What a tag and a range are beside what they answer: a value each, made by
reading alone, equal to another of the same text and shown as it."""

from __future__ import annotations

import pytest

from lunarlight import locale
from lunarlight.locale import Range, Tag
from lunarlight_testing import unmade


@pytest.mark.parametrize("made", [Tag, Range])
def test_each_is_made_by_reading_alone(made: type[Tag] | type[Range]) -> None:
    with pytest.raises(TypeError, match=rf"is read with {made.__name__}\.parse"):
        made()


def test_each_is_a_value_shown_as_its_text() -> None:
    tag, other = Tag.parse("nl-BE"), Tag.parse("nl-BE")
    assert (str(tag), repr(tag)) == ("nl-BE", "Tag('nl-BE')")
    assert {tag, other} == {tag}
    asked = Range.parse("nl-BE")
    assert (str(asked), repr(asked)) == ("nl-BE", "Range('nl-BE')")
    assert {asked, Range.parse("nl-BE")} == {asked}
    assert asked != tag


def test_a_range_of_a_tag_matches_it_and_what_is_more_specific() -> None:
    asked = Range.of(Tag.parse("nl"))
    assert asked == Range.parse("nl")
    assert asked.matches(Tag.parse("nl-BE"))
    assert not asked.matches(Tag.parse("en"))


@pytest.mark.parametrize("made", [Tag, Range])
def test_each_is_told_from_another_and_from_its_text(made: type[Tag] | type[Range]) -> None:
    first, second = made.parse("nl"), made.parse("sv")
    assert first != second
    assert second != first
    assert first != "nl"


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(locale) == {"Range": "Range(not made)", "Tag": "Tag(not made)"}
