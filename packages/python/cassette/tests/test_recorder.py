"""What a recorder and a replay do beside the vectors: a credential is sent
and never handed over nor shown, a recording is dated by its clock, and a
client says how a request went unanswered, or gives it up."""

from __future__ import annotations

import json
import time
from datetime import UTC, datetime

import pytest

from lunarlight.cassette import (
    UNANSWERED,
    Cassette,
    Matching,
    ReadError,
    Recorder,
    Refused,
    Renumbering,
    Replay,
    Request,
    Response,
    Scrub,
    Strayed,
    TemplateError,
    Unanswered,
)
from lunarlight.redact import Keys
from lunarlight.secret import Secret, SecretText
from lunarlight_native import Fault, _native
from lunarlight_testing import at_once, shared, tables, vector

VALUE = "not-a-real-token-made-for-this-test"
SIGNED = Request(
    "GET",
    "https://api.example/v1/notes",
    [("authorization", SecretText(["Bearer ", Secret.named("API_TOKEN", VALUE)]))],
)


def at_nine() -> datetime:
    return datetime(2026, 12, 14, 9, tzinfo=UTC)


def fine(request: Request) -> Response:
    return Response(200, [("content-type", "text/plain")], b"ok")


def test_the_ways_a_request_goes_unanswered_are_the_crate_s() -> None:
    assert list(UNANSWERED) == ["unsendable", *tables("cassette")["FAILURES"]]
    with pytest.raises(ValueError, match="timed_out"):
        Unanswered("late")


def test_a_recorder_sends_a_credential_and_hands_none_over() -> None:
    sent: list[Request] = []

    def client(request: Request) -> Response:
        sent.append(request)
        return fine(request)

    recorder = Recorder(client, naming=True, clock=at_nine)
    assert recorder.send(SIGNED) == Response(200, (("content-type", "text/plain"),), b"ok")
    assert sent == [SIGNED]
    cassette = recorder.cassette()
    assert cassette.recorded_at == "2026-12-14T09:00:00Z"
    written = cassette.written()
    assert VALUE not in written
    assert "[REDACTED:API_TOKEN]" in written
    [exchange] = cassette.exchanges()
    assert exchange.latency_ms is None
    replay = Replay(Cassette(written), matching=Matching(headers=["authorization"]))
    assert replay.send(SIGNED).body == b"ok"
    replay.finish()


def test_a_secret_is_named_and_an_order_held_to_where_that_is_asked_for() -> None:
    recorder = Recorder(fine, clock=at_nine)
    other = Request("GET", "https://api.example/v1/tags")
    recorder.send(SIGNED)
    recorder.send(other)
    cassette = recorder.cassette()
    assert "API_TOKEN" not in cassette.written()
    replay = Replay(cassette)
    assert (replay.send(other).status, replay.send(SIGNED).status) == (200, 200)
    replay.finish()
    ordered = Replay(cassette, in_order=True)
    with pytest.raises(Unanswered):
        ordered.send(other)


def test_a_scrub_writes_what_it_is_told_in_place_of_a_secret() -> None:
    account = Secret("acme-corporation")
    scrub = Scrub(
        keys=Keys.none().named("pin"),
        shapes=[],
        knowing=[Secret(VALUE)],
        replacing=[(account, "acct-1")],
        renumbering=Renumbering(fewest=6, most=8, first=100000),
        keeping=["x-request-id"],
        at_most=64,
    )

    def client(request: Request) -> Response:
        return Response(200, [("x-request-id", "r-1")], f"acme-corporation {VALUE} 7654321".encode())

    recorder = Recorder(client, scrub=scrub, timing=True, clock=at_nine)
    recorder.send(Request("POST", "https://api.example/", body=b"x" * 65))
    [exchange] = recorder.cassette().exchanges()
    assert exchange.latency_ms == 0
    assert exchange.request.body.omitted == "too_long"
    assert exchange.response is not None
    assert exchange.response.headers == (("x-request-id", "r-1"),)
    assert exchange.response.body.held == b"acct-1 [REDACTED] 100000"
    assert exchange.response.body.scrubbed


def test_a_body_that_is_no_text_a_sealed_one_and_one_that_was_not_kept() -> None:
    answers = [Response(200, body=b"\xff\x00"), Response(200, body=None)]
    recorder = Recorder(lambda request: answers.pop(0), clock=at_nine)
    assert recorder.send(Request("POST", "https://api.example/a", body=b"\xfe")).body == b"\xff\x00"
    assert recorder.send(Request("POST", "https://api.example/b", body=VALUE.encode(), sealed=True)).body is None
    first, second = recorder.cassette().exchanges()
    assert first.request.body.held == b"\xfe"
    assert second.request.body.omitted == "secret"
    assert second.response is not None
    assert second.response.body.omitted == "too_long"


def test_a_request_the_client_leaves_unanswered_is_recorded_so() -> None:
    def client(request: Request) -> Response:
        raise Unanswered("timed_out")

    recorder = Recorder(client, clock=at_nine)
    with pytest.raises(Unanswered) as went:
        recorder.send(SIGNED)
    assert went.value.kind == "timed_out"
    [exchange] = recorder.cassette().exchanges()
    assert (exchange.response, exchange.failure) == (None, "timed_out")


def test_a_client_s_own_error_gives_the_send_up() -> None:
    broke = RuntimeError("the client broke")

    def client(request: Request) -> Response:
        raise broke

    recorder = Recorder(client, clock=at_nine)
    with pytest.raises(RuntimeError) as raised:
        recorder.send(SIGNED)
    assert raised.value is broke
    assert recorder.cassette().exchanges() == []


def test_what_strays_is_named_without_its_credentials() -> None:
    recorder = Recorder(fine, clock=at_nine)
    recorder.send(SIGNED)
    replay = Replay(recorder.cassette())
    stray = Request("GET", SecretText(["https://api.example/v2?key=", Secret(VALUE)]))
    with pytest.raises(Unanswered) as went:
        replay.send(stray)
    assert went.value.kind == "refused"
    with pytest.raises(Strayed) as strayed:
        replay.finish()
    assert len(strayed.value.unmatched) == 1
    assert [one.place for one in strayed.value.unused] == [0]
    assert "/v1/notes" in strayed.value.unused[0].request
    assert VALUE not in f"{strayed.value} {strayed.value.unmatched} {went.value}"
    lenient = Replay(Cassette('{"version":1,"exchanges":[]}'), strays_answered=True)
    with pytest.raises(Unanswered):
        lenient.send(SIGNED)
    lenient.finish()


def test_what_cannot_be_read_or_made_is_told_by_its_kind() -> None:
    with pytest.raises(ReadError) as unread:
        Cassette("{")
    assert (unread.value.kind, unread.value.meant) == ("not_json", None)
    empty = Cassette('{"version":1,"exchanges":[]}')
    adjacent = Matching(paths=["/notes/{id}", "/{a}{b}"])
    with pytest.raises(TemplateError) as template:
        Replay(empty, matching=adjacent)
    assert (template.value.kind, template.value.place) == ("adjacent", 1)
    replay = Replay(empty)
    traced = Request("TRACE", "https://api.example/")
    with pytest.raises(ValueError, match="the method is none of"):
        replay.send(traced)


def test_a_cassette_a_secret_is_still_in_is_refused_by_its_places() -> None:
    case = "scrub/a-known-secret-the-path-writes-otherwise"
    given, _ = vector(dict(shared("cassette"))[case], "cassette", case)
    known = [Secret(value) for value in given["scrub"]["knowing"]]
    cassette = Cassette(json.dumps(given["cassette"]))
    scrub = Scrub(knowing=known)
    with pytest.raises(Refused) as refused:
        cassette.scrubbed(scrub)
    assert refused.value.kind == "leak"
    assert refused.value.places
    for secret in known:
        assert secret.expose() not in f"{refused.value} {refused.value.places}"


def test_nothing_shows_a_secret_or_a_body() -> None:
    request = Request("POST", f"https://api.example/?token={VALUE}", SIGNED.headers, VALUE.encode())
    response = Response(200, [("set-cookie", VALUE)], VALUE.encode())
    recorder = Recorder(lambda sent: response, clock=at_nine)
    recorder.send(SIGNED)
    held = Cassette(
        '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/","headers":[],'
        f'"body":{{"text":["{VALUE}"]}}}},"response":{{"status":200,"headers":["x-key: {VALUE}"],'
        f'"body":{{"text":["{VALUE}"]}}}}}}]}}'
    )
    for shown in (request, response, recorder, recorder.cassette(), held, held.exchanges()):
        assert VALUE not in repr(shown)
        assert VALUE not in str(shown)


def test_threads_share_a_recorder_whose_clock_lets_another_run() -> None:
    def clock() -> datetime:
        time.sleep(0.001)
        return at_nine()

    recorder = Recorder(fine, clock=clock)

    def send() -> None:
        for _ in range(20):
            recorder.send(SIGNED)
            recorder.cassette()

    at_once([send, send, send])
    assert len(recorder.cassette().exchanges()) == 60


def test_how_long_an_answer_took_is_read_once_the_client_has_answered() -> None:
    read: list[datetime] = []

    def clock() -> datetime:
        read.append(datetime.fromtimestamp(1_797_000_000 + 0.25 * len(read), UTC))
        return read[-1]

    recorder = Recorder(fine, timing=True, clock=clock)
    recorder.send(SIGNED)
    [exchange] = recorder.cassette().exchanges()
    assert exchange.latency_ms == 250


def test_a_clock_that_raises_leaves_the_recording_undated() -> None:
    def clock() -> datetime:
        raise RuntimeError("no time")

    recorder = Recorder(fine, timing=True, clock=clock)
    recorder.send(SIGNED)
    cassette = recorder.cassette()
    [exchange] = cassette.exchanges()
    assert exchange.latency_ms == 0
    assert cassette.recorded_at is None
    assert "recorded_at" not in cassette.written()


def test_a_clock_that_calls_back_into_its_own_recorder_waits_for_nothing() -> None:
    inside: list[Recorder] = []

    def clock() -> datetime:
        if inside:
            inside.pop().cassette()
        return at_nine()

    recorder = Recorder(fine, clock=clock)
    inside.append(recorder)

    def send() -> None:
        recorder.send(SIGNED)
        inside.append(recorder)
        recorder.cassette()

    at_once([send], seconds=10)
    assert len(recorder.cassette().exchanges()) == 1


def test_a_recording_is_dated_by_the_host_s_clock_where_it_is_handed_none() -> None:
    before = datetime.now(UTC).replace(microsecond=0)
    recorder = Recorder(lambda request: Response(200))
    recorder.send(SIGNED)
    recorded = recorder.cassette().recorded_at
    assert recorded is not None
    assert before <= datetime.fromisoformat(recorded) <= datetime.now(UTC)


def test_a_recorder_of_what_is_no_recording_is_refused() -> None:
    with pytest.raises(ValueError, match=r"."):
        Recorder(lambda request: Response(200), timing="yes")  # type: ignore[arg-type]


def test_a_recording_that_still_holds_a_credential_is_handed_to_nobody() -> None:
    recorder = Recorder(lambda request: Response(200), scrub=Scrub(knowing=[Secret(VALUE)]))
    recorder.send(Request("GET", f"https://api.example/{VALUE.encode().hex()}"))
    with pytest.raises(Refused) as refused:
        recorder.cassette()
    assert refused.value.kind == "leak"
    assert VALUE not in str(refused.value)


def test_a_cassette_longer_than_is_read_is_not_written() -> None:
    most = tables("cassette")["LIMITS"]["bytes"]
    body = "x" * most
    text = (
        '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/","headers":[],'
        f'"body":{{"text":["{body}"]}}}},"failure":"broken"}}]}}'
    )
    cassette = Cassette(text, most_bytes=2 * most)
    with pytest.raises(ReadError) as refused:
        cassette.written()
    assert refused.value.kind == "too_long"


class _Asking:
    """An engine whose send asks the host ``question``, which no client
    answers."""

    def __init__(self, question: str) -> None:
        self.question = question

    def send(self, *_: object) -> object:
        return self

    def answer(self, _: str) -> object:
        raise AssertionError("it was answered")


@pytest.mark.parametrize("question", ['{"port": "clock", "call": "now"}', '{"port": "http", "call": "trace"}'])
def test_a_question_that_is_none_of_a_client_is_a_fault(question: str, monkeypatch: pytest.MonkeyPatch) -> None:
    recorder = Recorder(lambda request: Response(200))
    monkeypatch.setattr(_native, "Task", _Asking)
    object.__setattr__(recorder, "_native", _Asking(question))
    with pytest.raises(Fault, match="does not answer"):
        recorder.send(SIGNED)
