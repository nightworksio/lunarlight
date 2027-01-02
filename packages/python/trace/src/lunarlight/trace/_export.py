"""What is held as the request that sends it, and what came of it: a tracer,
a meter and a logger each take an export and settle its answer."""

from __future__ import annotations

import contextlib
import json
from collections.abc import Callable, Sequence
from itertools import islice, starmap
from typing import Any, Final, NamedTuple, TypeAlias, cast, final

from lunarlight.secret import Bound, Secret
from lunarlight_native import _native as native
from lunarlight_native import shown

from ._endpoint import Signal
from ._refused import ExportError, Unanswered, refusing

MOST_ANSWER: Final = 64 << 10
"""The most bytes of a collector's answer that are read."""


class Counts(NamedTuple):
    """What came of what was kept so far: ended and kept, dropped as the
    queue was full, not begun as there were no random bytes, taken by the
    collector, rejected by it, and failed."""

    ended: int
    dropped: int
    undrawn: int
    sent: int
    rejected: int
    failed: int


def read_counts(written: str) -> Counts:
    read = json.loads(written)
    return Counts(read["ended"], read["dropped"], read["undrawn"], read["sent"], read["rejected"], read["failed"])


_Hosts: TypeAlias = tuple[list[str], bool] | None
"""What the engine says a secret is bound to: its hosts and whether it goes
to them over plain ``http`` too, or nothing."""


def _secret(value: bytes, name: str | None, bound: _Hosts) -> tuple[Secret, _Hosts]:
    """The secret the engine handed back, and what it was bound to. Its plain
    text is a local of this frame alone, in which nothing fails."""
    return Secret(value, name), bound


def _bound(held: Secret, bound: _Hosts) -> Secret:
    """``held``, bound to the hosts it was: whoever sends the export may be
    led elsewhere by its answer."""
    if bound is None:
        return held
    hosts, plain = bound
    return held.bound_to(Bound(hosts).over_plain() if plain else Bound(hosts))


@final
class Export:
    """Records taken from a tracer, a meter or a logger, written as the
    request that sends them: its address and each header that holds a
    secret as a :class:`~lunarlight.secret.Secret`. It shows what and how
    many it sends, and its host. Each secret has its name and the hosts it was
    bound to, so a client that is led elsewhere refuses to take it there."""

    __slots__ = ("body", "headers", "host", "method", "most", "records", "signal", "url")

    signal: Signal
    records: int
    host: str
    method: str
    url: Secret
    headers: tuple[tuple[str, Secret | str], ...]
    body: bytes
    most: int | None

    def __init__(self, held: native.Export) -> None:
        request = json.loads(held.request())
        secrets = [_bound(*handed) for handed in starmap(_secret, held.expose_secrets())]

        def text(written: Any) -> Secret | str:
            if isinstance(written, str):
                return written
            [piece] = written
            place: int = piece["secret"]
            return secrets[place]

        url = text(request["url"])
        self.signal = cast(Signal, held.signal())
        self.records = held.records()
        self.host = held.host()
        self.method = request["method"]
        self.url = url if isinstance(url, Secret) else Secret(url)
        self.headers = tuple((name, text(value)) for name, value in request["headers"])
        self.body = held.body()
        self.most = request["most"]

    @shown
    def __repr__(self) -> str:
        return f"Export({self.records} {self.signal} to {self.host})"

    def __reduce__(self) -> Any:
        raise TypeError("an Export holds secrets, and is not pickled")


class Sent(NamedTuple):
    """What a collector answered a request with. It is shown by its status and
    the length of its body: what a collector says, and its headers, may hold a
    credential."""

    status: int
    headers: Sequence[tuple[str, str]] = ()
    body: bytes = b""

    def __repr__(self) -> str:
        return f"Sent({self.status}, {len(self.body)} bytes)"


Send = Callable[[Export], Sent]
"""A client: it sends an export's request, and answers what the collector
answered, or raises :class:`Unanswered`."""


def _answer(answer: Sent | Unanswered) -> tuple[str, bytes]:
    """``answer`` as the bridge reads one, and its body."""
    if isinstance(answer, Unanswered):
        return json.dumps({"unanswered": answer.kind}), b""
    return json.dumps({"status": answer.status, "headers": [list(header) for header in answer.headers]}), answer.body


class Settles:
    """What a tracer, a meter and a logger settle an answer through."""

    def _settled(self, held: Any, records: int, answer: Sent | Unanswered) -> int:
        written, body = _answer(answer)
        with refusing:
            taken: int = held.settle(records, written, body)
        return taken

    def _flushed(self, held: Any, rounds: int, take: Callable[[], Export | None], send: Send) -> int:
        """Sends what ``take`` takes through ``send``, at most ``rounds``
        times, and gives how many records the collector took."""
        sent = 0
        for taken in islice(iter(take, None), rounds):
            try:
                answer: Sent | Unanswered = send(taken)
            except Unanswered as unanswered:
                answer = unanswered
            except BaseException:
                # The records were taken for good: they are counted as failed.
                with contextlib.suppress(ExportError):
                    self._settled(held, taken.records, Unanswered("broken"))
                raise
            sent += self._settled(held, taken.records, answer)
        return sent
