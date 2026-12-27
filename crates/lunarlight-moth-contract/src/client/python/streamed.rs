//! What a Python client writes after itself for an operation that hands its
//! answer over unread, streams events or answers with a file.

/// What a client of an operation that hands its answer over unread
/// writes, after its client: the transport that streams one, and the
/// answer.
pub(super) const STREAMED: &str = r#"@_typing.runtime_checkable
class Streams(Transport, _typing.Protocol):
    """A transport that also hands over the body of an answer unread, for an
    operation that streams it."""

    def open(
        self, method: str, target: str, headers: dict[str, str], body: bytes | None
    ) -> tuple[int, dict[str, str], object]:
        """Sends a request to the service, as `send` does, and answers its
        status, its headers, each by its name in lower case, and its body:
        unread where the status is a success, and read whole as bytes
        otherwise."""
        ...


class Opened(_Unpickled):
    """An answer whose body the transport hands over unread, as it streams
    it."""

    __slots__ = ("_body", "_headers", "_status")

    def __init__(self, status: int, headers: dict[str, str], body: object) -> None:
        self._status = status
        self._headers = headers
        self._body = body

    @property
    def status(self) -> int:
        """Its status, a success."""
        return self._status

    @property
    def headers(self) -> dict[str, str]:
        """Each of its headers, by its name in lower case."""
        return self._headers

    @property
    def body(self) -> object:
        """Its body, as the transport streams it."""
        return self._body

    def __repr__(self) -> str:
        """Its status and its headers by name: a header's value or the body
        may hold a credential."""
        return f"Opened(status={self.status}, headers={list(self.headers)})"

    @property
    def content_type(self) -> str | None:
        """Its content type, where the answer says it."""
        return _header(self.headers, "content-type")

    @property
    def file_name(self) -> str | None:
        """The name of the file its body is, as its `content-disposition`
        gives it, where it does."""
        return _file_name(self.headers)


def _open(
    transport: Transport,
    method: str,
    target: str,
    body: object,
    hint: object,
    credentialed: dict[str, str] | None = None,
    refused: tuple[_enum.Enum, ...] = (),
    accept: str = "*/*",
) -> _typing.Any:
    """Sends a request that asks for `accept`, and answers its answer, its
    body unread; an error of its status, or of one of `refused` where its
    problem says so, where it is not a success. `hint` is the type of
    nothing it reads."""
    credentialed = _Headers(credentialed or {})
    if not isinstance(transport, Streams):
        raise TypeError("the transport does not stream an answer")
    headers, sent = _headed(accept, body, credentialed)
    status, answered, stream = transport.open(method, target, headers, sent)
    if not 200 <= status <= 299:
        stream = _Body(stream if isinstance(stream, bytes) else b"")
        answered = _Headers(answered)
        raise _failed(status, stream, refused)
    return Opened(status, answered, stream)"#;

/// What a client of an operation that answers with a stream of events
/// writes, after its client.
pub(super) const EVENTS: &str = r#"class Events[E]:
    """A stream of server-sent events, each one's data JSON of `E`, handed
    over unread: how heartbeats and resuming are read is the caller's own."""

    def __init__(self, opened: Opened, hint: object) -> None:
        self.opened = opened
        self._hint = hint

    def read(self, data: str) -> E:
        """The data of one event, read as JSON of its type."""
        try:
            return _read(self._hint, _json.loads(data))
        except (ValueError, _Unfit):
            # What the reader says may quote the event, so the error raised
            # below follows no other.
            pass
        error = ClientError(self.opened.status, data.encode(errors="replace"), "the event is not of its type")
        del data
        raise error


def _events(
    transport: Transport,
    method: str,
    target: str,
    body: object,
    hint: object,
    credentialed: dict[str, str] | None = None,
    refused: tuple[_enum.Enum, ...] = (),
) -> _typing.Any:
    """Sends a request whose answer is a stream of events, each one's data
    of `hint`, and answers the stream unread, as `_open` does."""
    credentialed = _Headers(credentialed or {})
    opened = _open(
        transport, method, target, body, hint, credentialed, refused, "text/event-stream"
    )
    return Events(opened, hint)"#;

/// What a client of an operation that answers with a file in memory
/// writes, after its client.
pub(super) const DOWNLOAD: &str = r#"_Bytes = bytes


class Download(_Unpickled):
    """A file the service answered with, held in memory."""

    __slots__ = ("_bytes", "_content_type", "_name")

    def __init__(self, name: str | None, content_type: str | None, bytes: _Bytes) -> None:
        self._name = name
        self._content_type = content_type
        self._bytes = bytes

    @property
    def name(self) -> str | None:
        """Its name, as its `content-disposition` gives it, where it does."""
        return self._name

    @property
    def content_type(self) -> str | None:
        """Its content type, where the answer says it."""
        return self._content_type

    @property
    def bytes(self) -> _Bytes:
        """Its bytes."""
        return self._bytes

    def __repr__(self) -> str:
        """Its name, its content type and how many bytes it has."""
        named = f"name={self._name!r}, content_type={self._content_type!r}"
        return f"Download({named}, bytes={len(self._bytes)})"


def _download(
    transport: Transport,
    method: str,
    target: str,
    body: object,
    hint: object,
    credentialed: dict[str, str] | None = None,
    refused: tuple[_enum.Enum, ...] = (),
    accept: str = "*/*",
) -> _typing.Any:
    """Sends a request that asks for `accept`, whose answer is a file, and
    answers the file, read whole. `hint` is the type of nothing it reads."""
    credentialed = _Headers(credentialed or {})
    _, answer, answered = _sent(
        transport, method, target, body, credentialed, refused, accept
    )
    return Download(_file_name(answered), _header(answered, "content-type"), bytes(answer))"#;
