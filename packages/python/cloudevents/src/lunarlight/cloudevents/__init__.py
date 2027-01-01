"""An event as CloudEvents 1.0 writes one, read and written as JSON, as a
batch in JSON and over HTTP, with the engine of the Rust crate
``lunarlight-cloudevents``, reached through ``lunarlight-native``.

:class:`Event` is one event, each of its attributes held to the
specification's rule for it as it is made, so an event there is can be
written. Its data is a :class:`Json`, a text or bytes, and an extension
nobody here knows is kept. :class:`Message` is an event over HTTP, and
:func:`received` reads one in whichever mode it came.

What is not an event raises :class:`CloudEventError`, which names an
attribute and never its value. An event, its data and a message show names
and lengths where they are printed.

The trace an event is a part of is in its extensions ``traceparent`` and
``tracestate``, texts as the headers of those names carry them.
"""

from __future__ import annotations

import base64
import dataclasses
import json
import re
from collections.abc import Iterable, Mapping
from typing import Any, Final, NamedTuple, Self, TypeAlias, final

import lunarlight_native
from lunarlight_native import Failure, Fault, Refusal, _native, shown

__all__ = [
    "BATCH_JSON",
    "EVENT_JSON",
    "HEADER_PREFIX",
    "SPEC_VERSION",
    "VERSION",
    "CloudEventError",
    "Event",
    "Json",
    "Limits",
    "Message",
    "Received",
    "Value",
    "received",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("cloudevents", VERSION)

SPEC_VERSION: Final = "1.0"
"""The version of the specification an event is written as."""

EVENT_JSON: Final = "application/cloudevents+json"
"""The media type of one event in JSON."""

BATCH_JSON: Final = "application/cloudevents-batch+json"
"""The media type of a batch of events in JSON."""

HEADER_PREFIX: Final = "ce-"
"""What the header of an attribute starts with."""

Value: TypeAlias = bool | int | str
"""The value of an extension: a boolean, a whole number of 32 bits or a
text. Over HTTP in the binary mode each is read back as a text."""


class CloudEventError(Refusal):
    """Why something is no event of CloudEvents 1.0: its ``kind``, the name
    every language shares, the ``attribute`` it is about where that has a
    name to give, and the place of its ``event`` in a batch, the first being
    0. It never holds a value."""

    def __init__(self, kind: str, message: str, attribute: str | None = None, event: int | None = None) -> None:
        super().__init__(kind, message)
        self.attribute = attribute
        self.event = event


def _raised(failure: Failure) -> CloudEventError | Fault | ValueError:
    """The engine's refusal as :class:`CloudEventError`; a request that could
    not be read, or a fault, as every package raises one."""
    return lunarlight_native.error(
        failure,
        {},
        default=lambda said: _refused(said.kind, said.message, said.detail),
    )


def _refused(kind: str, message: str, detail: dict[str, Any]) -> CloudEventError:
    """Why one event of a batch is none, as the engine says it."""
    return CloudEventError(kind, message, detail.get("attribute"), detail.get("event"))


@final
@dataclasses.dataclass(frozen=True, slots=True)
class Limits:
    """How much of what somebody else sent is read: the ``bytes`` of a
    document, or of a message with its attributes, the ``depth`` its JSON
    nests to, the ``extensions`` of one event and the ``events`` of a
    batch."""

    bytes: int = 1 << 20
    depth: int = 128
    extensions: int = 64
    events: int = 1000


@final
class Json:
    """A value of JSON, as the ``text`` that writes it, which is passed on
    byte for byte: ``json.loads(data.text)`` reads it."""

    __slots__ = ("text",)

    text: Final[str]

    def __init__(self, text: str) -> None:
        self.text = text

    @shown
    def __repr__(self) -> str:
        return f"Json({len(self.text)} characters)"


@final
class Event:
    """An event of CloudEvents 1.0: what tells it from every other event of
    its source, a reference to a URI that says where it happened, and what
    happened, with the attributes and the data it has beside.

    A ``data`` that is a ``str`` or ``bytes`` is of the media type
    ``datacontenttype``; a :class:`Json` is of JSON's, which it need not
    say.

    :raises CloudEventError: where an attribute is not to its rule, or the
        data is not of its media type.
    """

    __slots__ = ("_parts",)

    def __init__(
        self,
        id: str,
        source: str,
        type: str,
        *,
        datacontenttype: str | None = None,
        dataschema: str | None = None,
        subject: str | None = None,
        time: str | None = None,
        extensions: Mapping[str, Value] | None = None,
        data: Json | str | bytes | None = None,
    ) -> None:
        parts: dict[str, Any] = {
            "id": _legible(id),
            "source": _legible(source),
            "type": _legible(type),
            "datacontenttype": _legible(datacontenttype),
            "dataschema": _legible(dataschema),
            "subject": _legible(subject),
            "time": _legible(time),
            "extensions": {_legible(name): _scalar(value) for name, value in (extensions or {}).items()},
            "data": _written(data),
        }
        try:
            checked = _native.cloudevents_checked(json.dumps(parts))
        except Failure as failure:
            raise _raised(failure) from None
        self._parts: dict[str, Any] = json.loads(checked)

    @classmethod
    def _of(cls, parts: dict[str, Any]) -> Self:
        """The event the engine answered as ``parts``."""
        event = cls.__new__(cls)
        event._parts = parts
        return event

    @classmethod
    def from_json(cls, document: bytes, limits: Limits | None = None) -> Self:
        """The event ``document`` writes in JSON.

        :raises CloudEventError: where it is not JSON, not an event, or past
            a limit.
        """
        [event] = _read([(_CONTENT_TYPE, EVENT_JSON)], document, limits)["events"]
        return cls._of(event)

    @classmethod
    def batch_from_json(cls, document: bytes, limits: Limits | None = None) -> list[Self]:
        """The events of the batch ``document`` writes in JSON, in their
        order, read whole or not at all.

        :raises CloudEventError: as :meth:`from_json`, naming the place of
            its event.
        """
        return [cls._of(event) for event in _read([(_CONTENT_TYPE, BATCH_JSON)], document, limits)["events"]]

    @classmethod
    def each_of_batch(cls, document: bytes, limits: Limits | None = None) -> list[Self | CloudEventError]:
        """What is answered for each event of the batch ``document`` writes in
        JSON, in their order: the event, or the :class:`CloudEventError` that
        says why it is none. One that is none costs no other.

        :raises CloudEventError: where there is no batch to read events from:
            the document is too large, no JSON around its events or no array, or
            has more events than the limits allow.
        """
        try:
            read = json.loads(_native.cloudevents_each(document, _bounds(limits)))
        except Failure as failure:
            raise _raised(failure) from None
        return [
            cls._of(event["event"]) if "event" in event else _refused(**event["refused"]) for event in read["events"]
        ]

    def to_json(self) -> bytes:
        """The event as a JSON document, compact."""
        return Message.structured(self).body

    @staticmethod
    def batch_to_json(events: Iterable[Event]) -> bytes:
        """``events`` as the JSON document of a batch."""
        return Message.batched(events).body

    @property
    def id(self) -> str:
        """What tells it from every other event of its source."""
        said: str = self._parts["id"]
        return said

    @property
    def source(self) -> str:
        """Where it happened: a reference to a URI."""
        said: str = self._parts["source"]
        return said

    @property
    def type(self) -> str:
        """What happened."""
        said: str = self._parts["type"]
        return said

    @property
    def datacontenttype(self) -> str | None:
        """The media type of its data, where it says one: data that is a
        :class:`Json` is ``application/json`` where it does not."""
        return self._parts.get("datacontenttype")

    @property
    def dataschema(self) -> str | None:
        """The schema its data is as."""
        return self._parts.get("dataschema")

    @property
    def subject(self) -> str | None:
        """The thing of its source it is about."""
        return self._parts.get("subject")

    @property
    def time(self) -> str | None:
        """When it happened, as RFC 3339 writes a moment and as its producer
        wrote it."""
        return self._parts.get("time")

    @property
    def extensions(self) -> dict[str, Value]:
        """Every extension by its name, one nobody here knows among them, in
        the order of the names. It is a copy."""
        return dict(self._parts.get("extensions", {}))

    @property
    def data(self) -> Json | str | bytes | None:
        """Its data, or ``None`` where it has none."""
        held: dict[str, str] = self._parts.get("data", {})
        if "json" in held:
            return Json(held["json"])
        if "base64" in held:
            return base64.b64decode(held["base64"])
        return held.get("text")

    @shown
    def __repr__(self) -> str:
        others = [name for name in self._parts if name not in ("id", "type", "extensions", "data")]
        names = ", ".join([*others, *self.extensions])
        kind = next(iter(self._parts.get("data", {})), None)
        return f"Event(id={self.id!r}, type={self.type!r}, attributes=[{names}], data={kind})"


@final
class Message:
    """The ``headers`` and the ``body`` that carry events, for a request or a
    response alike: the media type of the body, and in the binary mode each
    attribute. It shows the names of its headers and the length of its
    body."""

    __slots__ = ("body", "headers")

    headers: Final[list[tuple[str, str]]]
    body: Final[bytes]

    def __init__(self, headers: list[tuple[str, str]], body: bytes) -> None:
        self.headers = headers
        self.body = body

    @classmethod
    def binary(cls, event: Event) -> Self:
        """``event`` in the binary mode: its attributes in headers, its data
        the body.

        :raises CloudEventError: of kind ``mode`` where the media type of its
            data is an event format's, which would be read as the event, and
            of kind ``charset`` where its data is a text whose media type
            names a character encoding other than UTF-8.
        """
        return cls._sent("binary", [event])

    @classmethod
    def structured(cls, event: Event) -> Self:
        """``event`` in the structured mode: the document it writes in the
        body."""
        return cls._sent("structured", [event])

    @classmethod
    def batched(cls, events: Iterable[Event]) -> Self:
        """``events`` in the batched mode, which is sent only to a receiver
        that asked for batches."""
        return cls._sent("batched", events)

    @classmethod
    def _sent(cls, mode: str, events: Iterable[Event]) -> Self:
        """The message of the mode ``mode`` that carries ``events``."""
        try:
            sent = json.loads(_native.cloudevents_message(mode, json.dumps([event._parts for event in events])))
        except Failure as failure:
            raise _raised(failure) from None
        return cls([(name, value) for name, value in sent["headers"]], base64.b64decode(sent["body"]))

    @shown
    def __repr__(self) -> str:
        return f"Message(headers={[name for name, _ in self.headers]}, body={len(self.body)} bytes)"


class Received(NamedTuple):
    """What a message carried: the ``mode`` it was in, ``"binary"``,
    ``"structured"`` or ``"batched"``, and its ``events``, one unless they
    came as a batch."""

    mode: str
    events: list[Event]


_CONTENT_TYPE: Final = "content-type"
"""The header that is the media type of a body."""


def received(headers: Iterable[tuple[str, str]], body: bytes, limits: Limits | None = None) -> Received:
    """The events of the message whose headers are ``headers``, each a name
    and a value, and whose body is ``body``, a request's or a response's, in
    whichever mode it is.

    A header that is none of an event's is passed over and never handed to
    the engine, since it may hold a credential.

    :raises CloudEventError: where they are no event of CloudEvents 1.0, or
        past a limit.
    """
    # A header is held to ASCII, so half of a character is handed over as
    # another past it, and refused as each is.
    own = [(_whole(name, "\ufffd"), _whole(value, "\ufffd")) for name, value in headers if _is_own(name.lower())]
    read = _read(own, body, limits)
    return Received(read["mode"], [Event._of(event) for event in read["events"]])


def _is_own(name: str) -> bool:
    """Whether the header ``name``, in lower case, is one an event is read
    from."""
    return name == _CONTENT_TYPE or name.startswith(HEADER_PREFIX)


def _read(headers: list[tuple[str, str]], body: bytes, limits: Limits | None) -> dict[str, Any]:
    """What the engine reads of a message, its mode and the parts of its
    events."""
    try:
        read: dict[str, Any] = json.loads(_native.cloudevents_received(json.dumps(headers), body, _bounds(limits)))
    except Failure as failure:
        raise _raised(failure) from None
    return read


def _bounds(limits: Limits | None) -> str:
    """``limits``, or the package's own, as the engine reads them."""
    return json.dumps(dataclasses.asdict(limits or Limits()))


_HALVES: Final = re.compile("[\ud800-\udfff]")
"""Half of a character, which a ``str`` may hold and no UTF-8 writes."""


def _whole(text: str, instead: str) -> str:
    """``text``, with ``instead`` for each half of a character it holds."""
    return _HALVES.sub(instead, text)


def _legible(text: str | None) -> str | None:
    """``text`` as the engine can be handed it. Half of a character goes as a
    control character, which no attribute, no name and no JSON may hold
    either, so the engine refuses it by the name of its attribute."""
    return None if text is None else _whole(text, "\0")


def _scalar(value: Any) -> Any:
    """The value of an extension as the engine can be handed it: one of no
    type an extension has as ``None``, which has none either."""
    if isinstance(value, str):
        return _legible(value)
    return value if isinstance(value, int) else None


def _written(data: Json | str | bytes | None) -> dict[str, str] | None:
    """``data`` as the engine reads it."""
    if data is None:
        return None
    if isinstance(data, Json):
        return {"json": _whole(data.text, "\0")}
    if isinstance(data, str):
        # A text may hold any character but half of one, and is then handed
        # over as what is no JSON, which is refused as no data of its type.
        return {"json": "\0"} if _HALVES.search(data) else {"text": data}
    return {"base64": base64.b64encode(data).decode("ascii")}
