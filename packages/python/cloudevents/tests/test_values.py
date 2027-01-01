"""What the classes of an event hold to: limits are not changed, one that was
refused says that it is not made, and an attribute is named."""

from __future__ import annotations

from lunarlight import cloudevents
from lunarlight.cloudevents import Event, Limits
from lunarlight_testing import by_name, unchanging, unmade


def test_limits_are_not_changed() -> None:
    assert unchanging(Limits())


def test_what_is_not_made_yet_is_shown_as_that() -> None:
    assert unmade(cloudevents) == {"Event": "Event(not made)", "Json": "Json(not made)", "Message": "Message(not made)"}


def test_what_is_taken_by_its_name_alone() -> None:
    assert by_name(Event) == {"data", "datacontenttype", "dataschema", "extensions", "subject", "time"}


def test_a_batch_is_written_of_the_events_it_is_handed_alone() -> None:
    event = Event("1", "/s", "t")
    assert event.batch_to_json([event, event]) == Event.batch_to_json([event, event])
