"""Cassettes of HTTP exchanges: read, scrubbed, played back to a test, and
recorded through the caller's own client, with the engine of the Rust crate
``lunarlight-cassette``, reached through ``lunarlight-native``.

A :class:`Cassette` is read from the text of its file. A :class:`Replay`
answers each :class:`Request` with what was recorded for the request it
matches, and :meth:`Replay.finish` says where a test strayed. A
:class:`Recorder` sends each request through the caller's :data:`Client`,
records it with its :class:`Response`, and hands over what it recorded
scrubbed: a recording that still holds a secret it sent or was told of,
escaped or in any of redact's spellings, is :class:`Refused` as a ``leak``.

A request's URL and headers may be a :class:`~lunarlight.secret.Secret` or a
:class:`~lunarlight.secret.SecretText`, so a credential crosses to the
engine beside the request and never as its text. Nothing here prints a
secret or a body.
"""

from __future__ import annotations

import base64
import json
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from datetime import UTC, datetime
from typing import Any, Final, NamedTuple, TypeAlias, cast, final

import lunarlight_native
from lunarlight.redact import Keys, Shape
from lunarlight.secret import Lent, Secret, SecretText, instant, without_credentials
from lunarlight_native import Failed, Failure, Fault, Refusal, shown, whole
from lunarlight_native import _native as native

__all__ = [
    "UNANSWERED",
    "VERSION",
    "Answered",
    "Asked",
    "Body",
    "Cassette",
    "Client",
    "Clock",
    "Exchange",
    "Matching",
    "ReadError",
    "Recorder",
    "Refused",
    "Renumbering",
    "Replay",
    "Request",
    "Response",
    "Scrub",
    "Strayed",
    "TemplateError",
    "Unanswered",
    "Unused",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("cassette", VERSION)

UNANSWERED: Final = ("unsendable", "refused", "unconnected", "broken", "timed_out")
"""The ways a request goes unanswered: ``unsendable``, a request no client
sends, which is not recorded, and the ways one that was sent fails."""


class ReadError(Refusal, ValueError):
    """A cassette that cannot be read, by its ``kind``, ``not_json``,
    ``too_long``, ``version`` or ``invalid``, with the name of the format it
    most likely ``meant`` where one is misspelt."""

    def __init__(self, kind: str, message: str, meant: str | None = None) -> None:
        super().__init__(kind, message)
        self.meant = meant


class Refused(Refusal, ValueError):
    """A scrub that hands nothing over, by its ``kind``: ``leak`` where a
    credential is still in the cassette, at the ``places`` it names, and any
    other where the rules make no redactor or what is left cannot be
    written. Neither it nor its message says the credential."""

    def __init__(self, kind: str, message: str, places: Sequence[str] = ()) -> None:
        super().__init__(kind, message)
        self.places = tuple(places)


class TemplateError(Refusal, ValueError):
    """A path template of a :class:`Matching` that cannot be read, by its
    ``kind`` and its ``place`` among them, the first being 0."""

    def __init__(self, kind: str, message: str, place: int) -> None:
        super().__init__(kind, message)
        self.place = place


class Unanswered(Refusal):
    """A request that went unanswered, by its ``kind``, one of
    :data:`UNANSWERED`. A :data:`Client` raises one to say how a request
    went unanswered, which is then recorded."""

    def __init__(self, kind: str, message: str | None = None) -> None:
        if kind not in UNANSWERED:
            raise ValueError(f"a request goes unanswered in one of these ways: {', '.join(UNANSWERED)}")
        super().__init__(kind, f"the request went unanswered: {kind}" if message is None else message)


class Unused(NamedTuple):
    """An exchange that had to be asked for and was not: its ``place`` in the
    cassette, the first being 0, and its ``request`` in a line."""

    place: int
    request: str


class Strayed(Refusal):
    """A replay that strayed from its cassette: each request that was none it
    holds, in a line without its credentials, ``unmatched``, and each
    exchange that had to be asked for and was not, ``unused``. Its kind is
    ``strayed``."""

    def __init__(self, message: str, unmatched: Sequence[str], unused: Sequence[Unused]) -> None:
        super().__init__("strayed", message)
        self.unmatched = tuple(unmatched)
        self.unused = tuple(unused)


def _unread(failure: Failure) -> ReadError | Fault | ValueError:
    return lunarlight_native.error(
        failure, {}, default=lambda said: ReadError(said.kind, said.message, said.detail.get("meant"))
    )


def _refused(failure: Failure) -> Refused | Fault | ValueError:
    return lunarlight_native.error(
        failure,
        # A leak always says where it is.
        {"leak": lambda said: Refused(said.kind, said.message, said.detail["places"])},
        default=lambda said: Refused(said.kind, said.message),
    )


def _unanswered(failure: Failure) -> Unanswered | Fault | ValueError:
    return lunarlight_native.error(failure, _WAYS)


def _way(said: Failed) -> Unanswered:
    return Unanswered(said.kind, said.message)


_WAYS: Final[Mapping[str, Callable[[Failed], Unanswered]]] = dict.fromkeys(UNANSWERED, _way)


def _length(body: bytes | None) -> str:
    """How a body is shown: by its length alone."""
    return "None" if body is None else f"<{len(body)} bytes>"


@final
@dataclass(frozen=True, slots=True)
class Body:
    """A body as a cassette holds it: its bytes, ``held``, and whether
    scrubbing changed them, or ``None`` and why it was ``omitted``,
    ``too_long`` or ``secret``."""

    held: bytes | None
    scrubbed: bool = False
    omitted: str | None = None

    @shown
    def __repr__(self) -> str:
        return f"Body(held={_length(self.held)}, scrubbed={self.scrubbed}, omitted={self.omitted!r})"


@final
@dataclass(frozen=True, slots=True)
class Asked:
    """A request as a cassette holds it."""

    method: str
    url: str
    headers: tuple[tuple[str, str], ...]
    body: Body

    @shown
    def __repr__(self) -> str:
        return f"Asked({self.method} {without_credentials(self.url)}, {_named(self.headers)}, {self.body!r})"


@final
@dataclass(frozen=True, slots=True)
class Answered:
    """A response as a cassette holds it."""

    status: int
    headers: tuple[tuple[str, str], ...]
    body: Body

    @shown
    def __repr__(self) -> str:
        return f"Answered({self.status}, {_named(self.headers)}, {self.body!r})"


@final
@dataclass(frozen=True, slots=True)
class Exchange:
    """A ``request``, and the ``response`` it was answered, or ``None`` and
    the ``failure`` it went unanswered by, one of :data:`UNANSWERED`; with
    how long that took, where it was kept, and why no connection was made,
    ``unconnected``, ``timed_out`` or ``untrusted``, where that is how it
    failed and the cassette says."""

    request: Asked
    response: Answered | None
    failure: str | None
    latency_ms: int | None
    unconnected: str | None = None


def _named(headers: Sequence[tuple[str, object]]) -> str:
    """How headers are shown: by their names alone."""
    return f"headers={[name for name, _ in headers]}"


def _bytes(form: Mapping[str, Any]) -> bytes:
    """The bytes of a body the engine writes, as text or in base64."""
    return base64.b64decode(form["base64"]) if "base64" in form else str(form["text"]).encode()


def _form(body: bytes) -> dict[str, str]:
    """``body`` as the engine reads one: its text, or its bytes in base64
    where they are no UTF-8."""
    try:
        return {"text": body.decode()}
    except UnicodeDecodeError:
        return {"base64": base64.b64encode(body).decode("ascii")}


def _pairs(headers: Sequence[Sequence[str]]) -> tuple[tuple[str, str], ...]:
    return tuple((name, value) for name, value in headers)


def _body(written: Mapping[str, Any]) -> Body:
    if "omitted" in written:
        return Body(None, omitted=written["omitted"])
    return Body(_bytes(written), written["scrubbed"])


def _exchange(written: Mapping[str, Any]) -> Exchange:
    request, response = written["request"], written.get("response")
    return Exchange(
        Asked(request["method"], request["url"], _pairs(request["headers"]), _body(request["body"])),
        None
        if response is None
        else Answered(response["status"], _pairs(response["headers"]), _body(response["body"])),
        # One that was not answered says how it went.
        written["failure"] if response is None else None,
        written["latency_ms"],
        written.get("unconnected"),
    )


@final
@dataclass(frozen=True, slots=True, kw_only=True)
class Renumbering:
    """The ids a scrub renumbers: of ``fewest`` to ``most`` digits, from
    ``first``."""

    fewest: int
    most: int
    first: int


@final
@dataclass(frozen=True, slots=True, kw_only=True)
class Scrub:
    """What a cassette is scrubbed of, a part left out being what ships.

    ``keys`` and ``shapes`` are the redactor's rules, as
    :class:`~lunarlight.redact.Redactor` takes them, whose marker a cassette
    is always written with; ``knowing`` the secrets
    it is told of beside those a request carried; ``replacing`` what is
    written for each secret that is an account or a name not to be written;
    ``renumbering`` the ids it renumbers; ``keeping`` the response headers it
    keeps beside those that ship; ``showing`` the headers whose values it
    keeps as they are, though their names say they carry a credential, as a
    webhook's signature a replay checks; and ``at_most`` the longest body it
    keeps, in bytes.
    """

    keys: Keys | None = None
    shapes: Sequence[Shape] | None = None
    knowing: Sequence[Secret] = ()
    replacing: Sequence[tuple[Secret, str]] = ()
    renumbering: Renumbering | None = None
    keeping: Sequence[str] = ()
    showing: Sequence[str] = ()
    at_most: int | None = None

    def _written(self, lent: Lent) -> dict[str, Any]:
        """The scrub as the engine reads one, each secret added to
        ``lent``."""
        rules: dict[str, Any] = {}
        if self.keys is not None:
            rules["keys"] = self.keys._written()
        if self.shapes is not None:
            rules["shapes"] = [shape._written for shape in self.shapes]
        written: dict[str, Any] = {
            "rules": rules,
            "knowing": [lent.place(secret) for secret in self.knowing],
            "replacing": [[lent.place(secret), text] for secret, text in self.replacing],
            "keeping": list(self.keeping),
            "showing": list(self.showing),
        }
        if self.renumbering is not None:
            ids = self.renumbering
            written["renumbering"] = {"digits": [ids.fewest, ids.most], "first": ids.first}
        if self.at_most is not None:
            written["at_most"] = self.at_most
        return written


@final
class Cassette:
    """Recorded HTTP exchanges, read from the ``text`` of a file or handed
    over by a :class:`Recorder`. A file longer than ``most_bytes`` is not
    read, 16 MiB where it is left out.

    What a file holds is the file's to say: one written elsewhere may hold
    what a recorder here would have scrubbed, which :meth:`scrubbed` takes
    out.

    :raises ReadError: where the text is no cassette.
    """

    __slots__ = ("_native",)

    _native: native.Cassette

    def __init__(self, text: str, *, most_bytes: int | None = None) -> None:
        limits = {} if most_bytes is None else {"bytes": most_bytes}
        try:
            self._native = native.Cassette.read(whole(text), json.dumps(limits))
        except Failure as failure:
            raise _unread(failure) from None

    @classmethod
    def _of(cls, held: native.Cassette) -> Cassette:
        cassette = cls.__new__(cls)
        cassette._native = held
        return cassette

    def _read(self) -> dict[str, Any]:
        held: dict[str, Any] = json.loads(self._native.exchanges())
        return held

    @property
    def recorded_at(self) -> str | None:
        """When it was recorded, as RFC 3339 writes an instant, where it
        says."""
        at = self._read()["recorded_at"]
        return None if at is None else str(at)

    def exchanges(self) -> list[Exchange]:
        """The exchanges it holds, in the order they were recorded."""
        return [_exchange(written) for written in self._read()["exchanges"]]

    def written(self) -> str:
        """The text of its file, as every language writes it.

        :raises ReadError: where it holds what no file can, a request no
            client sends.
        """
        try:
            return self._native.written()
        except Failure as failure:
            raise _unread(failure) from None

    def scrubbed(self, scrub: Scrub | None = None) -> Cassette:
        """The cassette, scrubbed by ``scrub``, or by what ships: for one
        recorded elsewhere, or before these rules.

        :raises Refused: where a credential is still in it, or the rules make
            no redactor.
        """
        lent = Lent()
        written = json.dumps((scrub or Scrub())._written(lent))
        try:
            return Cassette._of(self._native.scrubbed(written, lent.expose(), lent.names()))
        except Failure as failure:
            raise _refused(failure) from None


@final
@dataclass(frozen=True, slots=True)
class Request:
    """A request as it is sent: its ``method``, its ``url`` and ``headers``,
    each of which may carry a secret, its ``body``, and whether that is
    ``sealed``: it carries a secret, and is not recorded."""

    method: str
    url: str | Secret | SecretText
    headers: Sequence[tuple[str, str | Secret | SecretText]] = ()
    body: bytes = b""
    sealed: bool = False

    @shown
    def __repr__(self) -> str:
        url = without_credentials(SecretText.of(self.url).redacted())
        return f"Request({self.method} {url}, {_named(self.headers)}, body={_length(self.body)}, sealed={self.sealed})"

    def _written(self, lent: Lent) -> str:
        """The request as the engine reads one, each secret added to
        ``lent``."""
        return json.dumps(
            {
                "method": self.method,
                "url": lent.pieces(SecretText.of(self.url)),
                "headers": [[name, lent.pieces(SecretText.of(value))] for name, value in self.headers],
                "body": _form(self.body),
                "sealed": self.sealed,
            }
        )


@final
@dataclass(frozen=True, slots=True)
class Response:
    """What a request was answered: its ``status``, its ``headers`` as they
    were answered, and its ``body``, ``None`` where it was not kept."""

    status: int
    headers: Sequence[tuple[str, str]] = ()
    body: bytes | None = b""

    @shown
    def __repr__(self) -> str:
        return f"Response({self.status}, {_named(self.headers)}, body={_length(self.body)})"

    @classmethod
    def _of(cls, answer: str) -> Response:
        said = json.loads(answer)
        return cls(said["status"], _pairs(said["headers"]), None if said["body"] is None else _bytes(said["body"]))

    def _written(self) -> dict[str, Any]:
        return {
            "status": self.status,
            "headers": [[name, value] for name, value in self.headers],
            "body": None if self.body is None else _form(self.body),
        }


@final
@dataclass(frozen=True, slots=True, kw_only=True)
class Matching:
    """When a request is the one that was recorded: always by its method, its
    URL and its body, and beside them by ``paths``, templates such as
    ``/notes/{id}`` that two paths are the same for; ``query``, the keys the
    query is compared by, or ``None`` for all of it; and ``headers``, those
    that are compared."""

    paths: Sequence[str] = ()
    query: Sequence[str] | None = None
    headers: Sequence[str] = ()

    def _written(self) -> dict[str, Any]:
        written = {"paths": list(self.paths), "headers": list(self.headers)}
        # Left out for all of it: the engine refuses one that is ``None``.
        if self.query is not None:
            written["query"] = list(self.query)
        return written


@final
class Replay:
    """``cassette`` played back: each request is answered with what was
    recorded for the request it matches, by ``matching``. Each exchange
    answers once and has to be asked for.

    With ``repeating``, the last exchange that matches answers again; with
    ``in_order``, requests come in the order they were recorded in; and with
    ``strays_answered``, a request the cassette holds no answer to passes at
    :meth:`finish`.

    :raises TemplateError: where a path template cannot be read.
    """

    __slots__ = ("_native",)

    _native: native.Replay

    def __init__(
        self,
        cassette: Cassette,
        *,
        matching: Matching | None = None,
        repeating: bool = False,
        in_order: bool = False,
        strays_answered: bool = False,
    ) -> None:
        rules = {
            "matching": (matching or Matching())._written(),
            "repeating": repeating,
            "in_order": in_order,
            "strays_answered": strays_answered,
        }
        try:
            self._native = native.Replay(cassette._native, json.dumps(rules))
        except Failure as failure:
            raise lunarlight_native.error(
                failure, {}, default=lambda said: TemplateError(said.kind, said.message, int(said.detail["place"]))
            ) from None

    def send(self, request: Request) -> Response:
        """The answer to ``request``.

        :raises Unanswered: ``refused`` where the cassette holds no answer to
            it, or the way it was recorded as unanswered.
        :raises ValueError: where its method is none a client sends.
        """
        lent = Lent()
        written = request._written(lent)
        try:
            return Response._of(self._native.send(written, lent.expose(), lent.names()))
        except Failure as failure:
            raise _unanswered(failure) from None

    def finish(self) -> None:
        """Ends the replay, where every request was one the cassette holds
        and every exchange that had to be asked for was.

        :raises Strayed: where not, naming each.
        """
        try:
            self._native.finish()
        except Failure as failure:
            raise lunarlight_native.error(failure, {"strayed": _strayed}) from None


def _strayed(said: Failed) -> Strayed:
    unused = [Unused(int(one["place"]), str(one["request"])) for one in said.detail["unused"]]
    return Strayed(said.message, said.detail["unmatched"], unused)


Client: TypeAlias = Callable[[Request], Response]
"""What sends a request as the caller's own client sends it, and answers its
response, with a ``body`` of ``None`` where it was longer than the client
keeps. It raises :class:`Unanswered` with the way a request went unanswered,
which is recorded; whatever else it raises gives the send up, is raised by
:meth:`Recorder.send`, and leaves the request out of the recording."""

Clock: TypeAlias = Callable[[], datetime]
"""What a recorder reads the time from: called with nothing, it answers the
instant it is, a ``datetime`` with its offset from UTC. One that raises
leaves what it would date undated."""


def _now() -> datetime:
    """The host's clock, which a recorder reads where it is handed none."""
    return datetime.now(UTC)


@final
class Recorder:
    """What sends each request through ``client`` and records it with its
    answer, dated by ``clock``. :meth:`cassette` hands over what it recorded,
    scrubbed by ``scrub``. It may be shared by threads.

    The clock is read before each call that may need the time, and once the
    client has answered, while nothing of the recorder is locked, so a clock
    may call back into it. What a clock raises is not raised again: one that
    raises, or tells no instant, leaves the recording undated.

    With ``timing`` it keeps how long each answer took, which is another time
    in every recording. With ``naming`` it writes the name of each secret in
    a URL or a header, ``[REDACTED:API_TOKEN]``, so a replay tells one token
    from another.

    :raises Refused: where the rules of ``scrub`` make no redactor.
    """

    __slots__ = ("_client", "_native")

    _client: Client
    _native: native.Recorder

    def __init__(
        self,
        client: Client,
        *,
        scrub: Scrub | None = None,
        timing: bool = False,
        naming: bool = False,
        clock: Clock = _now,
    ) -> None:
        lent = Lent()
        recording = {"scrub": (scrub or Scrub())._written(lent), "timing": timing, "naming": naming}
        self._client = client
        try:
            self._native = native.Recorder(
                json.dumps(recording), lent.expose(), lent.names(), lambda: instant(clock()).timestamp() * 1000.0
            )
        except Failure as failure:
            raise _refused(failure) from None

    def send(self, request: Request) -> Response:
        """Sends ``request`` through the client and records it with its
        answer, which it answers as the client did.

        :raises Unanswered: the way the client says it went unanswered, or
            ``unsendable`` for a request no client sends, which is neither
            sent nor recorded.
        :raises ValueError: where its method is none a client sends, or the
            client's answer is no response.
        """

        def answer(question: dict[str, Any]) -> dict[str, Any]:
            if (question["port"], question["call"]) != ("http", "send"):
                raise Fault("the engine asked the client what it does not answer")
            try:
                return {"ok": self._client(request)._written()}
            except Unanswered as went:
                return {"error": went.kind}
            finally:
                # How long the answer took is read now, before the engine
                # takes it.
                self._native.read_clock()

        lent = Lent()
        written = request._written(lent)
        try:
            step = self._native.send(written, lent.expose(), lent.names())
            return Response._of(cast(str, lunarlight_native.asked(step, answer)))
        except Failure as failure:
            raise _unanswered(failure) from None

    def cassette(self) -> Cassette:
        """What was recorded, scrubbed: what a test writes to its file with
        :meth:`Cassette.written`.

        :raises Refused: where a credential is still in it, naming the places
            it is at.
        """
        try:
            return Cassette._of(self._native.cassette())
        except Failure as failure:
            raise _refused(failure) from None
