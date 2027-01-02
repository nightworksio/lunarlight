"""Nothing prints a credential: an endpoint, an export and what holds them
show the collector's host alone, however the address carries a token."""

from __future__ import annotations

import pickle
import re
from datetime import UTC, datetime
from typing import Any

import pytest

from lunarlight.redact import Redactor
from lunarlight.secret import Bound, Secret
from lunarlight.trace import Endpoint, Logger, Meter, Sent, Tracer
from lunarlight_testing import raising

TOKEN = "hunter2-token"
URL = f"https://user:pass@collector.example:4318/v1/traces?token={TOKEN}"
AT = datetime(2027, 1, 15, 8, tzinfo=UTC)
HIDDEN = (TOKEN, "user", "pass", "4318", "/v1/traces")


def shown(value: object) -> list[str]:
    # A span shows its random ids, whose hex digits spell the port now and
    # then, so they are left out of what is read.
    texts = [str(value), repr(value), f"{value}", f"{[value]}", f"{value!r:>80}"]
    return [re.sub(r"[0-9a-f]{16,}", "", text) for text in texts]


def test_an_endpoint_and_its_export_show_the_host_alone() -> None:
    endpoint = Endpoint.json(URL).header("authorization", Secret(f"Bearer {TOKEN}"))
    assert endpoint.host == "collector.example"
    assert repr(endpoint) == "Endpoint(json, collector.example)"
    tracer = Tracer("notes", endpoint, Redactor(), clock=lambda: AT)
    span = tracer.begin("work")
    assert span is not None
    span.end()
    export = tracer.take()
    assert export is not None
    assert repr(export) == "Export(1 traces to collector.example)"
    logger = Logger("notes", endpoint, Redactor())
    meter = Meter("notes", Redactor(), "delta")
    for value in (endpoint, export, tracer, span, logger, meter, export.url, *export.headers):
        for text in shown(value):
            for hidden in HIDDEN:
                assert hidden not in text, text
    # The client alone reads the whole address and the headers.
    assert export.url.expose() == URL
    assert [(name, value if isinstance(value, str) else value.expose()) for name, value in export.headers] == [
        ("content-type", "application/json"),
        ("authorization", f"Bearer {TOKEN}"),
    ]
    assert export.most == 65536
    for held in (endpoint, export):
        with pytest.raises(TypeError):
            pickle.dumps(held)
    assert tracer.settle(export, Sent(200, body=b"{}")) == 1


def test_an_export_hands_its_secrets_over_as_they_were_bound() -> None:
    url = Secret(URL, "COLLECTOR_URL").only_to(["collector.example"])
    hosts = Bound(["collector.example", "cdn.example"]).over_plain()
    key = Secret(f"Bearer {TOKEN}", "COLLECTOR_KEY").bound_to(hosts)
    endpoint = Endpoint.json(url).header("authorization", key)
    tracer = Tracer("notes", endpoint, Redactor(), clock=lambda: AT)
    span = tracer.begin("work")
    assert span is not None
    span.end()
    export = tracer.take()
    assert export is not None
    sent = dict(export.headers)["authorization"]
    assert isinstance(sent, Secret)
    for given, handed in ((url, export.url), (key, sent)):
        assert handed.expose() == given.expose()
        assert handed.name == given.name
        assert handed.bound == given.bound
        assert handed.misdirected("evil.example", True) is not None


def test_what_a_collector_answers_is_shown_by_its_status_and_length() -> None:
    sent = Sent(401, [("set-cookie", TOKEN)], f"no {TOKEN}".encode())
    assert (repr(sent), str(sent), f"{[sent]}") == (
        "Sent(401, 16 bytes)",
        "Sent(401, 16 bytes)",
        "[Sent(401, 16 bytes)]",
    )


def test_a_collector_s_header_is_a_secret() -> None:
    endpoint = Endpoint.json(URL)
    with pytest.raises(TypeError):
        endpoint.header("authorization", f"Bearer {TOKEN}")  # type: ignore[arg-type]


def test_no_traceback_of_a_refused_endpoint_shows_its_address_or_a_header() -> None:
    header = Secret(f"Bearer {TOKEN}")
    refused = [("authorization", header)]
    protocol: Any = "carrier pigeon"
    shown = raising(lambda: Endpoint(protocol, Secret(URL), None, refused))
    assert "lunarlight/trace/_endpoint.py" in shown
    assert "Endpoint(not made)" in shown
    assert TOKEN not in shown


def test_a_span_is_named_by_a_text_that_holds_half_of_a_character() -> None:
    # A path that is no UTF-8 holds one, and Python's own error of it would
    # carry the name before any redactor read it.
    tracer = Tracer("notes", Endpoint.json(URL), Redactor(), clock=lambda: AT)
    span = tracer.begin("work")
    assert span is not None
    span.name("GET /\udcff")
    span.end()
    export = tracer.take()
    assert export is not None
    assert "GET /\ufffd" in export.body.decode()
