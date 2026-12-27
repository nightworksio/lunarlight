//! A client in Python: `client.py`, the operations over a transport of the
//! caller's and the reader and writer of the types' JSON, beside the
//! types.

use lunarlight_codegen::{Casing, Language, Place, Writer};
use lunarlight_moth::Keyed;

use super::{Answered, Call, HEADER, Piece, Source, doc, keyed, literal, named};
use crate::carrier::Carrier;
use crate::operation::{Held, Refusal};

/// What `client.py` holds before its operations: its imports, the
/// transport, the error and the client's constructor.
const OPENING: &str = r#"from __future__ import annotations

import dataclasses as _dataclasses
import enum as _enum
import json as _json
import sys as _sys
import types as _builtin_types
import typing as _typing
import urllib.parse as _parse

from . import types as _types

class Transport(_typing.Protocol):
    """What sends a request to the service and receives its answer: the caller's HTTP client."""

    def send(
        self, method: str, target: str, headers: dict[str, str], body: bytes | None
    ) -> tuple[int, bytes, dict[str, str]]:
        """Sends a request to the service, and answers its status, its body,
        and its headers, each by its name in lower case.

        The method is in upper case, the target is the path and the query,
        which the transport joins to the service's address, and the body is
        JSON where the request has one.
        """
        ...

class _Unpickled:
    """What holds a credential, or an answer that may: a pickle of it, or a copy
    made as one is, would write it out."""

    __slots__ = ()

    def __reduce_ex__(self, protocol: object) -> _typing.NoReturn:
        self.__getstate__()

    def __reduce__(self) -> _typing.NoReturn:
        self.__getstate__()

    def __getstate__(self) -> _typing.NoReturn:
        raise TypeError(
            f"a {type(self).__name__} is not pickled: what it holds may be a credential"
        )

class _Headers(dict[str, str]):
    """Headers, of which a traceback that shows a frame's names shows no
    value."""

    def __repr__(self) -> str:
        return f"headers {list(self)}"

class _Body(bytes):
    """A body, of which a traceback that shows a frame's names shows its
    length."""

    def __repr__(self) -> str:
        return f"{len(self)} bytes"

class ClientError(_Unpickled, Exception):
    """An answer whose status is not a success, or whose body is not of its
    type, with its status and its body: a problem, as RFC 9457 writes one,
    where it is not a success, and the refusal its `code` says, where the
    operation names it."""

    __slots__ = ("_body",)

    def __init__(
        self, status: int, body: bytes, message: str, refusal: _enum.Enum | None = None
    ) -> None:
        super().__init__(message)
        self.status = status
        self.refusal = refusal
        self._body = bytes(body)

    @property
    def body(self) -> bytes:
        """Its body, which neither `repr` nor `vars` shows: it may hold a
        credential."""
        return self._body

    def invalid(self) -> tuple[list[tuple[str, str]], bool] | None:
        """The places of the request's body that are off its type, where the
        answer's body is a problem that names them in `errors` and
        `errors_cut`, and None where it is not: each place its JSON Pointer
        in the body and the keyword of the type's schema it does not meet
        there, and whether the body is off at more places than are named."""
        try:
            problem = _json.loads(self.body)
        except ValueError:
            return None
        if not isinstance(problem, dict):
            return None
        errors, cut = problem.get("errors"), problem.get("errors_cut")
        if not isinstance(errors, list) or not isinstance(cut, bool):
            return None
        places: list[tuple[str, str]] = []
        for place in errors:
            if not isinstance(place, dict):
                return None
            pointer, reason = place.get("pointer"), place.get("reason")
            if not isinstance(pointer, str) or not isinstance(reason, str):
                return None
            places.append((pointer, reason))
        return places, cut

class Client:
    """The service's operations, each sent through its transport."""

    def __init__(self, transport: Transport) -> None:
        self._transport = transport"#;

/// The client of a guarded contract, after the client's doc; its `repr`
/// leaves the credential out.
const GUARDED: &str = r#"    __slots__ = ("_credential", "_transport")

    def __init__(self, transport: Transport, credential: str | None = None) -> None:
        self._transport = transport
        self._credential = credential

    def __repr__(self) -> str:
        return f"Client({self._transport!r})"

    def _credentialed(self) -> dict[str, str]:
        """The header of the credential, where the client holds one."""
        if self._credential is None:
            return {}"#;

/// The last import of [`OPENING`], and the same with what a key is drawn
/// from after it, which a client of an operation asked with a key imports.
const PARSE: &str = "import urllib.parse as _parse\n";
const UUID: &str = "import urllib.parse as _parse\nimport uuid as _uuid\n";

/// Where the client's constructor starts in [`OPENING`], which a guarded
/// contract's client writes otherwise.
const CONSTRUCTOR: &str = "    def __init__(self, transport: Transport)";

/// What a client of an operation that hands its answer over unread
/// writes, after its client: the transport that streams one, and the
/// answer.
const STREAMED: &str = r#"@_typing.runtime_checkable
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
const EVENTS: &str = r#"class Events[E]:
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
        error = ClientError(self.opened.status, data.encode(), "the event is not of its type")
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
const DOWNLOAD: &str = r#"_Bytes = bytes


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

/// What a client of an operation that answers with a file, or hands its
/// answer over unread, writes, after its client: how it reads a header
/// and the name of a file.
const HEADERS: &str = r#"def _header(headers: dict[str, str], name: str) -> str | None:
    """The value of the header `name` among `headers`, where one is there."""
    return next((value for key, value in headers.items() if key.lower() == name), None)


def _file_name(headers: dict[str, str]) -> str | None:
    """The name of a file, as the header `content-disposition` among
    `headers` gives it: `filename*`, in UTF-8 and escaped as RFC 8187
    writes it, before `filename`."""
    disposition = _header(headers, "content-disposition")
    if disposition is None:
        return None
    parameters: dict[str, str] = {}
    for part in disposition.split(";"):
        name, equals, value = part.partition("=")
        if equals:
            parameters.setdefault(name.strip().lower(), value.strip())
    charset, quotes, escaped = parameters.get("filename*", "").partition("''")
    if quotes and charset.lower() == "utf-8":
        try:
            return _parse.unquote(escaped, errors="strict")
        except UnicodeDecodeError:
            pass
    plain = parameters.get("filename")
    return None if plain is None else plain.strip('"')"#;

/// The member of `Refusal` of the code `code`, in upper case as Python
/// names a constant.
fn refusal_member(code: &str) -> String {
    named(Language::Python, code, Casing::Snake, Place::Member).to_ascii_uppercase()
}

/// Writes `Refusal`, a member for each of `refused`, of its code.
fn refusals(writer: &mut Writer, refused: &[&Refusal]) {
    writer.line("class Refusal(_enum.Enum):");
    writer.indent();
    writer.line("\"\"\"Each problem an operation of the service names, by its code.\"\"\"");
    writer.blank();
    for refusal in refused {
        writer.line(&format!(
            "{} = {}",
            refusal_member(&refusal.code),
            literal(Language::Python, &refusal.code)
        ));
    }
    writer.dedent();
}

/// Writes what `client.py` holds before its operations, of a credential
/// sent as `carrier` says where the contract has one, and leaves the
/// client's class open.
fn opening(writer: &mut Writer, carrier: Option<&Carrier>, keys: bool) {
    let opening = if keys {
        OPENING.replace(PARSE, UUID)
    } else {
        OPENING.to_owned()
    };
    let Some(carrier) = carrier else {
        writer.line(&opening);
        writer.indent();
        return;
    };
    let (start, _) = opening.split_at(opening.find(CONSTRUCTOR).unwrap_or(opening.len()));
    let start = start.replace("class Client:", "class Client(_Unpickled):");
    writer.line(start.replace(
        "\"\"\"The service's operations, each sent through its transport.\"\"\"",
        "\"\"\"The service's operations, each sent through its transport, and each but a\n    public one with its credential.\"\"\"",
    ).trim_end());
    writer.blank();
    writer.line(GUARDED);
    writer.indent().indent();
    let value = if carrier.is_bearer() {
        "f\"Bearer {self._credential}\""
    } else {
        "self._credential"
    };
    writer.line(&format!(
        "return {{{}: {value}}}",
        literal(Language::Python, carrier.header_name())
    ));
    writer.dedent();
}

/// What `client.py` holds after its operations: the reader and the writer
/// of the types' JSON, and the writer of a path's and a query's values.
const CLOSING: &str = r#"class _Unfit(Exception):
    """A value that is not of the type it is read as."""

def _segment(value: str) -> str:
    """`value` as a path's segment holds it as itself: every byte of it but
    a letter, a digit and `-._~` escaped."""
    return _parse.quote(value, safe="")

def _query(pairs: list[tuple[str, str | list[str] | None]]) -> str:
    """The query of each value of `pairs` that is given, each a pair of its
    own."""
    given = [
        _segment(name) + "=" + _segment(each)
        for name, value in pairs
        for each in ([value] if isinstance(value, str) else value or [])
    ]
    return "?" + "&".join(given) if given else ""

def _failed(status: int, answer: bytes, refused: tuple[_enum.Enum, ...]) -> ClientError:
    """The error of an answer that is not a success the operation names: of
    the refusal among `refused` its problem's `code` says, where its status
    is an error's."""
    try:
        problem = _json.loads(answer)
    except ValueError:
        problem = None
    code = problem.get("code") if isinstance(problem, dict) else None
    for refusal in refused:
        if status >= 400 and refusal.value == code:
            return ClientError(
                status, answer, f"the service refused the request: {code}", refusal
            )
    return ClientError(status, answer, f"the service answered {status}")

def _sent(
    transport: Transport,
    method: str,
    target: str,
    body: object,
    credentialed: dict[str, str] | None,
    refused: tuple[_enum.Enum, ...],
    accept: str = "application/json",
    declined: _typing.Collection[int] = (),
) -> tuple[int, bytes, dict[str, str]]:
    """Sends a request that asks for `accept`, of `body` as JSON where it is
    not None, and with the headers of `credentialed`, a credential's and a
    key's, and answers the status, the body and the headers of its answer,
    which is a success, or of a status of `declined` and no problem; an
    error of one of `refused` where its problem says so."""
    credentialed = _Headers(credentialed or {})
    headers, sent = _headed(accept, body, credentialed)
    status, answer, answered = transport.send(method, target, headers, sent)
    answer, answered = _Body(answer), _Headers(answered)
    wrong = not 200 <= status <= 299 and status not in declined
    if wrong or (declined and _problem(answered)):
        raise _failed(status, answer, refused)
    return status, answer, answered

def _problem(headers: dict[str, str]) -> bool:
    """Whether an answer of `headers` is a problem, as RFC 9457 writes one,
    by its content type: an error, though its status is one the operation
    answers on."""
    return any(
        name.lower() == "content-type"
        and value.lstrip().lower().startswith("application/problem+json")
        for name, value in headers.items()
    )

def _answered(status: int, answer: bytes, hint: object) -> _typing.Any:
    """`answer` read as JSON of `hint`, or None where `hint` is None."""
    if hint is None:
        return None
    try:
        return _read(hint, _json.loads(answer))
    except (ValueError, _Unfit):
        # What the reader says may quote the answer, so the error raised below
        # follows no other.
        pass
    raise ClientError(status, answer, "the answer is not of its type")

def _headed(
    accept: str, body: object, credentialed: dict[str, str] | None
) -> tuple[dict[str, str], bytes | None]:
    """The headers of a request that asks for `accept`, with those of
    `credentialed`, and its body, `body` as JSON where it is not None."""
    headers = _Headers({"accept": accept, **(credentialed or {})})
    sent = None
    if body is not None:
        headers["content-type"] = "application/json"
        written = _json.dumps(
            _written(body), ensure_ascii=False, allow_nan=False, separators=(",", ":")
        )
        sent = _Body(written.encode())
    return headers, sent

def _call(
    transport: Transport,
    method: str,
    target: str,
    body: object,
    hint: object,
    credentialed: dict[str, str] | None = None,
    refused: tuple[_enum.Enum, ...] = (),
) -> _typing.Any:
    """Sends a request and answers the body of its answer, of any status of
    success, read as JSON of `hint`."""
    credentialed = _Headers(credentialed or {})
    status, answer, _ = _sent(transport, method, target, body, credentialed, refused)
    return _answered(status, answer, hint)

def _calls(
    transport: Transport,
    method: str,
    target: str,
    body: object,
    hints: dict[int, object],
    credentialed: dict[str, str] | None = None,
    refused: tuple[_enum.Enum, ...] = (),
) -> _typing.Any:
    """Sends a request and answers the status of its answer and its body,
    read as JSON of the type `hints` gives the status, which names it."""
    credentialed = _Headers(credentialed or {})
    declined = [status for status in hints if status >= 400]
    status, answer, _ = _sent(
        transport, method, target, body, credentialed, refused, declined=declined
    )
    if status not in hints:
        raise _failed(status, answer, refused)
    return status, _answered(status, answer, hints[status])

def _value(alias: _typing.TypeAliasType) -> object:
    """What `alias` names. A module of the types imports the names its
    aliases use only for a checker, so a name it lacks is taken from the
    package of the types, which holds every one, and the value read again."""
    while True:
        try:
            return alias.__value__
        except NameError as error:
            module = _sys.modules.get(alias.__module__)
            name = error.name
            if module is None or name is None or name in vars(module) or not hasattr(_types, name):
                raise
            setattr(module, name, getattr(_types, name))

def _read(hint: object, value: object) -> _typing.Any:
    """`value`, read from JSON, as the type `hint` says."""
    while isinstance(hint, _typing.TypeAliasType):
        hint = _value(hint)
    if hint is _typing.Any:
        return value
    if hint is None or hint is type(None):
        if value is None:
            return None
        raise _Unfit
    origin = _typing.get_origin(hint)
    arguments = _typing.get_args(hint)
    if origin is _typing.Literal:
        if any(type(option) is type(value) and option == value for option in arguments):
            return value
        raise _Unfit
    if origin is _typing.Union or origin is _builtin_types.UnionType:
        for option in arguments:
            try:
                return _read(option, value)
            except _Unfit:
                continue
        raise _Unfit
    if origin is list and isinstance(value, list):
        return [_read(arguments[0], item) for item in value]
    if origin is tuple and isinstance(value, list) and len(value) == len(arguments):
        return tuple(_read(option, item) for option, item in zip(arguments, value))
    if origin is dict and isinstance(value, dict):
        return {name: _read(arguments[1], member) for name, member in value.items()}
    if hint is bool and isinstance(value, bool):
        return value
    if hint is int and isinstance(value, int) and not isinstance(value, bool):
        return value
    if hint is float and isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    if hint is str and isinstance(value, str):
        return value
@READ@    if isinstance(hint, type) and _dataclasses.is_dataclass(hint) and isinstance(value, dict):
        return _instance(hint, value)
    raise _Unfit

@OTHER@def _instance(cls: type, value: dict[str, object]) -> object:
    """`value`, a JSON object, as the dataclass `cls`: each field by its
    name in the JSON, one left out as its default, which only a field that
    may be left out has, `_UNSET`, beside a variant's tag."""
    hints = _typing.get_type_hints(cls, localns=vars(_types))
    arguments: dict[str, object] = {}
    named: set[str] = set()
    rest = None
    for field in _dataclasses.fields(cls):
        if field.metadata.get("rest"):
            rest = field
            continue
        name = field.metadata.get("json", field.name)
        named.add(name)
        if name in value:
            arguments[field.name] = _read(hints[field.name], value[name])
        elif not isinstance(field.default, _enum.Enum):
            raise _Unfit
    if rest is not None:
        members = {name: member for name, member in value.items() if name not in named}
        arguments[rest.name] = _read(hints[rest.name], members)
    return cls(**arguments)

def _written(value: object) -> object:
    """`value` as `json.dumps` writes it: a dataclass as its JSON's
    members, a field left out left out."""
@WRITTEN@    if _dataclasses.is_dataclass(value) and not isinstance(value, type):
        members: dict[str, object] = {}
        for field in _dataclasses.fields(value):
            member = getattr(value, field.name)
            if field.metadata.get("rest"):
                members.update({name: _written(kept) for name, kept in member.items()})
            elif not isinstance(member, _enum.Enum):
                members[field.metadata.get("json", field.name)] = _written(member)
        return members
    if isinstance(value, (list, tuple)):
        return [_written(item) for item in value]
    if isinstance(value, dict):
        return {name: _written(member) for name, member in value.items()}
    return value"#;

/// What the reader and the writer say of a value a union was not generated
/// with, where the types are open: each a place in [`CLOSING`] and its text.
const OPENED: [(&str, &str); 3] = [
    (
        "@READ@",
        r"    if (known := _known(hint)) is not None:
        return _other(hint, known, value)
",
    ),
    (
        "@OTHER@",
        r#"def _known(cls: object) -> _typing.Mapping[str, _typing.Any] | None:
    """What the dataclass `cls` of a value its union was not generated with
    is told apart by: what the union names, under `"known"`, and the tag it
    does under, where it has one. None for any other type."""
    if not _dataclasses.is_dataclass(cls):
        return None
    for field in _dataclasses.fields(cls):
        if "known" in field.metadata:
            return field.metadata
    return None

def _other(cls: _typing.Any, known: _typing.Mapping[str, _typing.Any], value: object) -> object:
    """`value`, whole, as `cls`, where it is one that the union of it does
    not name, as `known` says: one it does name is of a variant of its own,
    or of none."""
    if "tag" in known:
        said = value.get(known["tag"]) if isinstance(value, dict) else None
    elif isinstance(value, dict) and len(value) == 1:
        said = next(iter(value))
    else:
        said = value
    if not isinstance(said, str) or said in known["known"]:
        raise _Unfit
    return cls(value=value)

"#,
    ),
    (
        "@WRITTEN@",
        r"    if _known(type(value)) is not None:
        return _written(_typing.cast(_typing.Any, value).value)
",
    ),
];

/// The files of the client of `calls`: `__init__.py` and `client.py`, and
/// `types/__init__.py` where `untyped`, the contract naming no type. The types
/// are `open` where a union holds a value it was not generated with.
pub(super) fn files(
    calls: &[Call<'_>],
    untyped: bool,
    open: bool,
    carrier: Option<&Carrier>,
    refused: &[&Refusal],
) -> Vec<Source> {
    let mut package = Writer::new(Language::Python);
    package.comment(HEADER);
    package.blank();
    let streamed = calls.iter().any(Call::streamed);
    let mut exported = vec!["Client", "ClientError"];
    if calls.iter().any(|call| call.file() == Some(Held::Memory)) {
        exported.push("Download");
    }
    if calls.iter().any(|call| call.events().is_some()) {
        exported.push("Events");
    }
    let keys = keyed::any(calls);
    if keys {
        exported.push("IdempotencyKey");
    }
    if streamed {
        exported.push("Opened");
    }
    if !refused.is_empty() {
        exported.push("Refusal");
    }
    if streamed {
        exported.push("Streams");
    }
    exported.push("Transport");
    for name in exported {
        package.line(&format!("from .client import {name} as {name}"));
    }
    let mut client = Writer::new(Language::Python);
    client.comment(HEADER);
    client.blank();
    opening(&mut client, carrier, keys);
    for call in calls {
        client.blank();
        operation(&mut client, call);
    }
    client.dedent();
    client.blank();
    client.blank();
    if !refused.is_empty() {
        refusals(&mut client, refused);
        client.blank();
        client.blank();
    }
    let mut written = Vec::new();
    if keys {
        written.push(keyed::PYTHON);
    }
    if calls.iter().any(Call::streamed) {
        written.push(STREAMED);
    }
    if calls.iter().any(|call| call.events().is_some()) {
        written.push(EVENTS);
    }
    if calls.iter().any(|call| call.file() == Some(Held::Memory)) {
        written.push(DOWNLOAD);
    }
    if calls
        .iter()
        .any(|call| call.file().is_some() || call.streamed())
    {
        written.push(HEADERS);
    }
    for text in written {
        client.line(text);
        client.blank();
        client.blank();
    }
    client.line(
        &OPENED
            .iter()
            .fold(CLOSING.to_owned(), |closing, (at, opened)| {
                closing.replace(at, if open { opened } else { "" })
            }),
    );
    let mut files = vec![
        Source {
            path: "__init__.py".to_owned(),
            text: package.finish(),
        },
        Source {
            path: "client.py".to_owned(),
            text: client.finish(),
        },
    ];
    if untyped {
        let mut types = Writer::new(Language::Python);
        types.comment(HEADER);
        files.push(Source {
            path: "types/__init__.py".to_owned(),
            text: types.finish(),
        });
    }
    files
}

/// The name a method's receiver has, which Python does not keep for
/// itself, so a parameter of that name is kept clear of it as a word
/// Python keeps would be.
const RECEIVER: &str = "self";

/// A name of the contract as a Python variable, kept clear of the
/// receiver.
fn variable(name: &str) -> String {
    let variable = named(Language::Python, name, Casing::Snake, Place::Variable);
    if variable == RECEIVER {
        format!("{variable}_")
    } else {
        variable
    }
}

/// The type of the answer of `call`'s method, and what `_call` or `_calls`
/// reads it by: the type of its one success, or a tuple of the status and
/// the body of each of several, and the type of each by its status.
fn answer_and_hint(call: &Call<'_>) -> (String, String) {
    let typed = |answered: &Answered<'_>| match &answered.answer {
        Some((_, answer)) if answered.listed => format!("list[_types.{answer}]"),
        Some((_, answer)) => format!("_types.{answer}"),
        None => "None".to_owned(),
    };
    if let Some((_, event)) = call.events() {
        return (format!("Events[_types.{event}]"), format!("_types.{event}"));
    }
    match call.file() {
        Some(Held::Memory) => return ("Download".to_owned(), "None".to_owned()),
        Some(Held::Stream) => return ("Opened".to_owned(), "None".to_owned()),
        None => {}
    }
    if let Some(single) = call.single() {
        let typed = typed(single);
        return (typed.clone(), typed);
    }
    let each: Vec<String> = call
        .answers
        .iter()
        .map(|answered| {
            format!(
                "tuple[_typing.Literal[{}], {}]",
                answered.status,
                typed(answered)
            )
        })
        .collect();
    let hints: Vec<String> = call
        .answers
        .iter()
        .map(|answered| format!("{}: {}", answered.status, typed(answered)))
        .collect();
    (each.join(" | "), format!("{{{}}}", hints.join(", ")))
}

/// The parameters of the method of `call`: the path's, and after `*`,
/// which has each of the rest given by its name, the query's that are
/// required, the body, the key each request is named by, the query's that
/// may be left out, and the key where it may be.
fn parameters(call: &Call<'_>) -> Vec<String> {
    let operation = call.operation;
    let mut parameters: Vec<String> = vec![RECEIVER.to_owned()];
    parameters.extend(
        call.path
            .iter()
            .map(|name| format!("{}: str", variable(name))),
    );
    let keywords = !call.required.is_empty()
        || operation.body.is_some()
        || !call.optional.is_empty()
        || operation.keyed.is_some();
    if keywords {
        parameters.push("*".to_owned());
    }
    let typed = |name: &str, after: &str| {
        let ty = if call.repeated(name) {
            "list[str]"
        } else {
            "str"
        };
        format!("{}: {ty}{after}", variable(name))
    };
    parameters.extend(call.required.iter().map(|name| typed(name, "")));
    if let Some(body) = &call.body {
        parameters.push(if call.body_listed {
            format!("body: list[_types.{body}]")
        } else {
            format!("body: _types.{body}")
        });
    }
    let key = variable(keyed::NAME);
    if operation.keyed == Some(Keyed::Required) {
        parameters.push(format!("{key}: IdempotencyKey"));
    }
    parameters.extend(
        call.optional
            .iter()
            .map(|name| typed(name, " | None = None")),
    );
    if operation.keyed == Some(Keyed::Optional) {
        parameters.push(format!("{key}: IdempotencyKey | None = None"));
    }
    parameters
}

/// Writes the method of `call`.
fn operation(writer: &mut Writer, call: &Call<'_>) {
    let operation = call.operation;
    let parameters = parameters(call);
    let (answer, hint) = answer_and_hint(call);
    let name = named(
        Language::Python,
        &operation.name,
        Casing::Snake,
        Place::Member,
    );
    writer.open(&format!(
        "def {name}({}) -> {answer}:",
        parameters.join(", ")
    ));
    if let Some(doc) = doc(operation, |said| format!("Deprecated {said}.")) {
        writer.doc(&doc);
    }
    let mut target: Vec<String> = call
        .pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => literal(Language::Python, text),
            Piece::Parameter(name) => format!("_segment({})", variable(name)),
        })
        .collect();
    if call.queried() {
        let pairs: Vec<String> = call
            .queries()
            .map(|name| format!("({}, {})", literal(Language::Python, name), variable(name)))
            .collect();
        target.push(format!("_query([{}])", pairs.join(", ")));
    }
    let body = if operation.body.is_some() {
        "body"
    } else {
        "None"
    };
    let function = if call.events().is_some() {
        "_events"
    } else if call.file() == Some(Held::Stream) {
        "_open"
    } else if call.file() == Some(Held::Memory) {
        "_download"
    } else if call.single().is_some() {
        "_call"
    } else {
        "_calls"
    };
    let answered =
        call.file().is_some() || call.single().is_none_or(|single| single.answer.is_some());
    let key = variable(keyed::NAME);
    let held = format!("{{\"idempotency-key\": {key}.value}}");
    let mut headers = Vec::new();
    if call.guarded {
        headers.push("self._credentialed()".to_owned());
    }
    headers.extend(operation.keyed.map(|keyed| match keyed {
        Keyed::Required => held,
        Keyed::Optional => format!("({{}} if {key} is None else {held})"),
    }));
    // Two are one mapping of both.
    let credentialed = if headers.is_empty() {
        String::new()
    } else {
        format!(", {}", headers.join(" | "))
    };
    let named: Vec<String> = operation
        .refusals
        .iter()
        .map(|refusal| format!("Refusal.{},", refusal_member(&refusal.code)))
        .collect();
    let refused = if named.is_empty() {
        String::new()
    } else {
        format!(", refused=({})", named.join(" "))
    };
    // A file of one content type is asked for; one of any, and each other
    // answer, as its sender asks where it is told nothing.
    let accept = call.media().map_or_else(String::new, |media| {
        format!(", accept={}", literal(Language::Python, media))
    });
    let call = format!(
        "{function}(self._transport, {}, {}, {body}, {hint}{credentialed}{refused}{accept})",
        literal(Language::Python, operation.method.as_str()),
        target.join(" + "),
    );
    if answered {
        writer.line(&format!("return {call}"));
    } else {
        writer.line(&call);
    }
    writer.dedent();
}
