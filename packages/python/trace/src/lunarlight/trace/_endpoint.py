"""The collector what is kept is sent to, whose address and headers are
secrets."""

from __future__ import annotations

import json
from collections.abc import Sequence
from typing import Any, Final, Literal, final

from lunarlight.secret import Lent, Secret
from lunarlight_native import _native as native

from ._refused import called

Encoding = Literal["json", "protobuf", "grpc"]
"""How what is sent is written."""

ENCODINGS: Final[tuple[Encoding, ...]] = ("json", "protobuf", "grpc")
"""Every encoding."""

Signal = Literal["traces", "metrics", "logs"]
"""What a service says of its work, each sent apart."""

SIGNALS: Final[tuple[Signal, ...]] = ("traces", "metrics", "logs")
"""Every signal, in the order OTLP numbers them."""


@final
class Endpoint:
    """A collector's address for one signal, how what is sent to it is
    written, and the headers each request to it carries. The whole address
    and every header's value are secrets: it shows its encoding and its host
    alone.

    One bound to other hosts than the collector's is refused as it is made,
    with a ``ValueError`` that names the secret and the host."""

    __slots__ = ("_encoding", "_headers", "_native", "_signal", "_url")

    def __init__(
        self, encoding: Encoding, url: Secret | str, signal: Signal | None, headers: Sequence[tuple[str, Secret]]
    ) -> None:
        self._encoding = encoding
        self._url = url if isinstance(url, Secret) else Secret(url)
        self._signal = signal
        self._headers = tuple(headers)
        lent = Lent()
        given: dict[str, Any] = {
            "encoding": encoding,
            "url": [{"secret": lent.place(self._url)}],
            "headers": [[name, lent.place(value)] for name, value in self._headers],
        }
        if signal is not None:
            given["signal"] = signal
        self._native = called(
            lambda: native.TraceEndpoint(json.dumps(given), lent.expose(), lent.names(), lent.bounds())
        )

    @staticmethod
    def json(url: Secret | str) -> Endpoint:
        """The collector at ``url``, the whole address what is held is
        posted to as OTLP in JSON."""
        return Endpoint("json", url, None, ())

    @staticmethod
    def protobuf(url: Secret | str) -> Endpoint:
        """The collector at ``url``, posted to as OTLP in binary protobuf."""
        return Endpoint("protobuf", url, None, ())

    @staticmethod
    def grpc(origin: Secret | str, signal: Signal) -> Endpoint:
        """The collector at ``origin``, sent ``signal`` over gRPC, to the
        path of its service."""
        return Endpoint("grpc", origin, signal, ())

    def header(self, name: str, value: Secret) -> Endpoint:
        """The same, each request carrying the header ``name`` of ``value``
        beside the others."""
        if not isinstance(value, Secret):
            raise TypeError("a collector's header is a Secret")
        return Endpoint(self._encoding, self._url, self._signal, (*self._headers, (name, value)))

    @property
    def encoding(self) -> Encoding:
        """How what is sent to it is written."""
        return self._encoding

    @property
    def host(self) -> str:
        """The host its address names, without its port."""
        return self._native.host()

    def __repr__(self) -> str:
        # One that is refused is a local of the frame the refusal comes from,
        # and is shown with it, before the engine has read its host.
        host = self.host if hasattr(self, "_native") else "refused"
        return f"Endpoint({self._encoding}, {host})"

    def __reduce__(self) -> Any:
        raise TypeError("an Endpoint holds secrets, and is not pickled")
