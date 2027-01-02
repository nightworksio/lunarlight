"""The notes client in Python, run over a transport that answers as each
call below says: what it sends, and the types it reads back."""

import copy
import dataclasses
import json
import pickle
import re
import sys
import traceback

sys.path.insert(0, sys.argv[1])

from contract import Client, ClientError, Download, Events, IdempotencyKey, Opened, Refusal, types  # noqa: E402


class Fake:
    """A transport that keeps what it is sent and answers in turn."""

    def __init__(self, answers):
        self.answers = list(answers)
        self.sent = []

    def send(self, method, target, headers, body):
        self.sent.append((method, target, headers, body))
        answer = self.answers.pop(0)
        return answer if len(answer) == 3 else (*answer, {})

    def open(self, method, target, headers, body):
        status, answer, answered = self.send(method, target, headers, body)
        return status, answered or {"content-type": "text/event-stream"}, answer


NOTE = {
    "text": "hi",
    "created-at": "2026-12-14",
    "owner": {"id": "o 1", "pinned": {"text": "p"}},
    "tags": ["a"],
    "meta": {"n": 2},
}
fake = Fake(
    [
        (200, json.dumps(NOTE).encode()),
        (201, b'{"text": "new"}'),
        (204, b""),
        (204, b""),
        (200, b'{"kind": "square", "side": 3}'),
        (404, b'{"title": "Not Found", "status": 404}'),
        (200, b'{"text": 3}'),
        (200, b'{"text": "kept"}'),
        (202, b'{"id": "o 2"}'),
        (204, b""),
        (206, b'{"text": "kept"}'),
        (202, b'{"text": "kept"}'),
        (200, b'{"text": "found"}'),
        (200, b'{"text": "found"}'),
    ]
)
client = Client(fake, "s3cret")
assert "s3cret" not in repr(client), repr(client)

note = client.show_note("a/b c", version="2")
assert fake.sent[0][:2] == ("GET", "/notes/a%2Fb%20c?version=2"), fake.sent[0]
assert fake.sent[0][3] is None, fake.sent[0]
assert fake.sent[0][2]["x-token"] == "s3cret", fake.sent[0]
assert isinstance(note, types.Note), note
assert note.text == "hi" and note.created_at == "2026-12-14", note
assert isinstance(note.owner, types.Owner) and note.owner.id == "o 1", note
assert isinstance(note.owner.pinned, types.Note), note
assert note.owner.pinned.text == "p", note
assert note.tags == ["a"] and note.meta == {"n": 2}, note

written = client.write_note(draft="yes", body=types.NewNote(text="new"))
assert fake.sent[1][:2] == ("POST", "/notes?draft=yes"), fake.sent[1]
assert fake.sent[1][2]["content-type"] == "application/json", fake.sent[1]
assert json.loads(fake.sent[1][3]) == {"text": "new"}, fake.sent[1]
assert written.text == "new" and written.owner is types._UNSET, written
try:
    client.write_note(draft="yes", body=types.NewNote(text="s3cret\ud800"))
except ValueError as error:
    assert type(error) is ValueError and error.__context__ is None, repr(error)
    assert str(error) == "the request's body has a lone surrogate at character 15", error
    shown = traceback.TracebackException.from_exception(error, capture_locals=True).stack
    assert shown[-1].name == "_encoded" and "s3cret" not in repr(shown[-1].locals), shown[-1].locals
else:
    raise AssertionError("a body that is no text was sent")

assert client.forget_note("x") is None
assert fake.sent[2][:2] == ("DELETE", "/notes/x"), fake.sent[2]
assert "x-token" not in fake.sent[2][2], fake.sent[2]

client.draw("c", body=types.ShapeCircle(radius=2.5))
assert fake.sent[3][:2] == ("PUT", "/shapes/c:draw"), fake.sent[3]
assert json.loads(fake.sent[3][3]) == {"kind": "circle", "radius": 2.5}, fake.sent[3]

try:
    client.draw("c", body=types.ShapeCircle(radius=float("nan")))
except ValueError:
    pass
else:
    raise AssertionError("a number that is not finite was sent")
assert len(fake.sent) == 4, fake.sent

shape = client.show_shape("s")
assert isinstance(shape, types.ShapeSquare) and shape.side == 3, shape

for status in (404, 200):
    try:
        client.show_note("x")
    except ClientError as error:
        assert error.status == status, error
    else:
        raise AssertionError(f"an answer of {status} was taken")

status, kept = client.archive_note("a")
assert fake.sent[7][:2] == ("POST", "/notes/a/archive"), fake.sent[7]
assert status == 200 and isinstance(kept, types.Note) and kept.text == "kept", kept
status, owner = client.archive_note("a")
assert status == 202 and isinstance(owner, types.Owner) and owner.id == "o 2", owner
assert client.archive_note("a") == (204, None)
for status in (206, 202):
    try:
        client.archive_note("a")
    except ClientError as error:
        assert error.status == status, error
    else:
        raise AssertionError(f"an answer of {status} was taken")

assert client.find_notes(tag=["a b", "c"]).text == "found"
assert fake.sent[-1][1] == "/notes?tag=a%20b&tag=c", fake.sent[-1]
client.find_notes(tag=[], not_=["d"])
assert fake.sent[-1][1] == "/notes?not=d", fake.sent[-1]
assert fake.sent[-1][2]["x-token"] == "s3cret", fake.sent[-1]

refusing = Fake(
    [
        (409, b'{"title": "Taken", "code": "NOTE_TAKEN"}'),
        (409, b'{"code": "NOTE_SHIPPED"}'),
        (410, b'{"code": "NOTE_GONE"}'),
        (206, b'{"code": "NOTE_SHIPPED"}'),
        (500, b"not a problem"),
    ]
)
refused = Client(refusing, "s3cret")
for call, refusal, status in (
    (lambda: refused.write_note(draft="no", body=types.NewNote(text="new")), Refusal.NOTE_TAKEN, 409),
    (lambda: refused.write_note(draft="no", body=types.NewNote(text="new")), None, 409),
    (lambda: refused.archive_note("a"), Refusal.NOTE_GONE, 410),
    (lambda: refused.archive_note("a"), None, 206),
    (lambda: refused.archive_note("a"), None, 500),
):
    try:
        call()
    except ClientError as error:
        assert (error.refusal, error.status) == (refusal, status), (error.refusal, error.status)
    else:
        raise AssertionError(f"an answer of {status} was taken")
assert Refusal.NOTE_SHIPPED.value == "NOTE_SHIPPED"

unheld = Fake([(204, b""), (204, b"")])
Client(unheld).archive_note("a")
assert "x-token" not in unheld.sent[0][2], unheld.sent[0]

# The places a `422` names are read from its problem, and none from a body
# that names them otherwise or not at all.
places = b'{"status":422,"errors":[{"pointer":"/text","reason":"minLength","more":1}],"errors_cut":true}'
assert ClientError(422, places, "off").invalid() == ([("/text", "minLength")], True)
assert ClientError(422, b'{"errors":[],"errors_cut":false}', "off").invalid() == ([], False)
for body in [b'{"title":"Not Found"}', b'', b'[]', b'null', b'{"errors":[],"errors_cut":0}', b'{"errors":[{"pointer":1,"reason":"type"}],"errors_cut":false}', b'{"errors":[{"pointer":"/a"}],"errors_cut":false}', b'{"errors":[null],"errors_cut":false}', b'{"errors":{},"errors_cut":false}', b'{"errors_cut":false}', b"\xff"]:
    assert ClientError(422, body, "off").invalid() is None, body

streaming = Fake(
    [(200, b'data: {"text": "a"}\n\n'), (410, b'{"code": "NOTE_GONE"}'), (404, b"")]
)
streamed = Client(streaming, "s3cret")
events = streamed.follow_note("n 1")
assert isinstance(events, Events), events
assert (events.opened.status, events.opened.body) == (200, b'data: {"text": "a"}\n\n'), events.opened
assert events.opened.headers == {"content-type": "text/event-stream"}, events.opened
method, target, headers, body = streaming.sent[0]
assert (method, target, body) == ("GET", "/notes/n%201/events", None), streaming.sent[0]
assert headers == {"accept": "text/event-stream", "x-token": "s3cret"}, headers
assert events.read('{"text": "a"}') == types.Note(text="a"), events.read('{"text": "a"}')
try:
    events.read('{"text": 3}')
except ClientError as error:
    assert str(error) == "the event is not of its type", error
    assert error.__cause__ is None and error.__context__ is None, "the reader's own words follow the error"
else:
    raise AssertionError("an event not of its type was read")
for status, refusal in ((410, Refusal.NOTE_GONE), (404, None)):
    try:
        streamed.follow_note("n")
    except ClientError as error:
        assert (error.status, error.refusal) == (status, refusal), (error.status, error.refusal)
    else:
        raise AssertionError(f"an answer of {status} was taken")

DISPOSITION = "attachment; filename=\"plain.txt\"; filename*=UTF-8''n%C3%B6te.txt"
filing = Fake(
    [
        (200, b"a note", {"Content-Type": "text/plain", "content-disposition": DISPOSITION}),
        (200, b"a stream", {"content-type": "text/plain", "content-disposition": "attachment; filename=\"plain.txt\""}),
        (404, b""),
    ]
)
filed = Client(filing, "s3cret")
download = filed.export_note("n")
assert (download.name, download.content_type, download.bytes) == ("n\u00f6te.txt", "text/plain", b"a note"), download
assert repr(download) == "Download(name='n\u00f6te.txt', content_type='text/plain', bytes=6)", repr(download)
assert filing.sent[0][2]["accept"] == "*/*", filing.sent[0]
opened = filed.download_note("n")
assert (opened.file_name, opened.content_type, opened.body) == ("plain.txt", "text/plain", b"a stream"), opened
assert repr(opened) == "Opened(status=200, headers=['content-type', 'content-disposition'])", repr(opened)
off = ClientError(500, b"s3cret", "off")
assert off.body == b"s3cret" and "s3cret" not in repr(off) + repr(vars(off)), "an error prints its body"
for holder in (Client(filing, "s3cret"), Download(None, None, b"s3cret"), Opened(200, {"x-token": "s3cret"}, b"s3cret")):
    assert not hasattr(holder, "__dict__") and not dataclasses.is_dataclass(holder), f"{type(holder)} shows what it holds"
for one in (pickle.loads(pickle.dumps(off)), copy.copy(off)):
    assert (type(one), one.status, one.body) == (ClientError, 500, b""), one
    assert str(one) == "off", one
assert b"s3cret" not in pickle.dumps(off) and off.__getstate__() is None, "a pickle holds the body"
for holder in (Client(filing, "s3cret"), Download(None, None, b"s3cret"), Opened(200, {}, b"s3cret")):
    for written in (pickle.dumps, copy.copy, lambda one: one.__reduce__(), lambda one: one.__getstate__()):
        try:
            written(holder)
        except TypeError as error:
            assert "is not pickled" in str(error), error
        else:
            raise AssertionError(f"{type(holder)} was written out")


class Raising:
    """A transport that does not reach the service."""

    def send(self, method, target, headers, body):
        assert headers["x-token"] == "s3cret", headers
        raise OSError("the service is not reached")


for transport in (Raising(), Fake([(500, b"s3cret", {"x-token": "s3cret"})]), Fake([(200, b'"s3cret"', {})])):
    try:
        Client(transport, "s3cret").show_note("n")
    except (OSError, ClientError) as error:
        shown = traceback.TracebackException.from_exception(error, capture_locals=True).stack
        frames = [frame for frame in shown if frame.filename.endswith("client.py")]
        assert frames, "no frame of the client is in the trace"
        assert "s3cret" not in repr([frame.locals for frame in frames]), [frame.locals for frame in frames]
    else:
        raise AssertionError("an answer that is none was taken")
try:
    filed.export_note("n")
except ClientError as error:
    assert error.status == 404, error.status
else:
    raise AssertionError("an answer of 404 was taken")

# The name of a file is the one `filename*` gives in UTF-8, and the one
# `filename` gives where that is in another charset or is not escaped as one.
for disposition, name in (
    ("attachment; filename*=latin-1''x.txt; filename=bare.txt", "bare.txt"),
    ("attachment; filename*=UTF-8''%FF.txt", None),
    ("attachment; filename*=UTF-8''%F", None),
    ("attachment; filename*=UTF-8''100%; filename=kept.txt", "kept.txt"),
    ("attachment; filename*=UTF-8''%+5.txt; filename=kept.txt", "kept.txt"),
    (None, None),
):
    named = Fake([(200, b"a note", {} if disposition is None else {"Content-Disposition": disposition})])
    read = Client(named, "s3cret").export_note("n").name
    assert read == name, (disposition, read)

listing = Fake(
    [
        (200, b'[{"text": "a"}, {"text": "b"}]'),
        (200, b"[]"),
        (200, b'{"text": "a"}'),
        (200, b'[{"text": "a"}, {"text": 3}]'),
        (200, b'[{"text": "kept"}]'),
        (202, b""),
    ]
)
listed = Client(listing, "s3cret")
notes = listed.list_notes()
assert notes == [types.Note(text="a"), types.Note(text="b")], notes
assert listing.sent[0][:2] == ("GET", "/notebook"), listing.sent[0]
assert listing.sent[0][2]["accept"] == "application/json", listing.sent[0]
assert listed.list_notes() == []
for what in ("one note", "a list that holds what is no note"):
    try:
        listed.list_notes()
    except ClientError as error:
        assert str(error) == "the answer is not of its type", error
        assert error.__cause__ is None and error.__context__ is None, "the reader's own words follow the error"
    else:
        raise AssertionError(f"{what} was read as a list of notes")
status, kept = listed.replace_notes(body=[types.NewNote(text="x"), types.NewNote(text="y")])
assert listing.sent[4][:2] == ("PUT", "/notebook"), listing.sent[4]
assert json.loads(listing.sent[4][3]) == [{"text": "x"}, {"text": "y"}], listing.sent[4]
assert status == 200 and kept == [types.Note(text="kept")], kept
assert listed.replace_notes(body=[]) == (202, None)
assert listing.sent[5][3] == b"[]", listing.sent[5]

picturing = Fake([(200, b"\x89PNG", {"content-type": "image/png"})])
picture = Client(picturing, "s3cret").show_picture("n 1")
assert (picture.name, picture.content_type, picture.bytes) == (None, "image/png", b"\x89PNG"), picture
assert picturing.sent[0][:2] == ("GET", "/notes/n%201/picture"), picturing.sent[0]
assert picturing.sent[0][2] == {"accept": "image/png", "x-token": "s3cret"}, picturing.sent[0]

keyed = Fake([(503, b""), (204, b""), (201, b'{"text": "copy"}'), (201, b'{"text": "copy"}')])
keying = Client(keyed, "s3cret")
key = IdempotencyKey.random()
assert re.fullmatch("[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}", key.value), key
assert key != IdempotencyKey.random()
try:
    keying.ship_note("a", idempotency_key=key)
except ClientError as error:
    assert error.status == 503, error
else:
    raise AssertionError("an answer of 503 was taken")
keying.ship_note("a", idempotency_key=key)
keying.copy_note("a", to="b", idempotency_key=key)
keying.copy_note("a")
named = [headers.get("idempotency-key") for _, _, headers, _ in keyed.sent]
assert named == [key.value, key.value, key.value, None], named
assert keyed.sent[2][1] == "/notes/a/copy?to=b", keyed.sent[2]
assert all(sent[2]["x-token"] == "s3cret" for sent in keyed.sent), keyed.sent
for text in ("a", "a b", "~!", 'a"', "k" * 255):
    assert IdempotencyKey(text).value == text
for text in ("", " a", "a ", '"a', "a\nb", "a\n", "caf\u00e9", "k" * 256):
    try:
        IdempotencyKey(text)
    except ValueError:
        pass
    else:
        raise AssertionError(f"{text!r} was taken as a key")

# A note archived before is answered with the note that is there,
# and a problem of the same status is an error.
problem = {"Content-Type": " Application/Problem+JSON; charset=utf-8"}
archiving = Client(
    Fake(
        [
            (200, b'{"text": "mine"}', {}),
            (409, b'{"text": "theirs"}', {}),
            (409, b'{"code": "NOTE_SHIPPED", "text": "none"}', problem),
            (409, b'{"text": "none"}', problem),
            (410, b'{"text": "none"}', {}),
        ]
    ),
    "s3cret",
)
assert archiving.archive_note("a") == (200, types.Note(text="mine"))
assert archiving.archive_note("a") == (409, types.Note(text="theirs"))
for status, refusal in ((409, Refusal.NOTE_SHIPPED), (409, None), (410, None)):
    try:
        archiving.archive_note("a")
    except ClientError as error:
        assert (error.status, error.refusal) == (status, refusal), error
    else:
        raise AssertionError(f"an error of {status} was taken")

print("it conforms")
