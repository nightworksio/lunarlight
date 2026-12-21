"""Nothing prints a credential: an endpoint, an export and what holds them
show the collector's host alone, however the address carries a token."""

from __future__ import annotations

import pickle
import re

import pytest

from lunarlight.redact import Redactor
from lunarlight.secret import Secret
from lunarlight.trace import Endpoint, Logger, Meter, Sent, Tracer

TOKEN = "hunter2-token"
URL = f"https://user:pass@collector.example:4318/v1/traces?token={TOKEN}"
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
    tracer = Tracer("notes", endpoint, Redactor(), clock=lambda: 1000.0)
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


def test_a_collector_s_header_is_a_secret() -> None:
    endpoint = Endpoint.json(URL)
    with pytest.raises(TypeError):
        endpoint.header("authorization", f"Bearer {TOKEN}")  # type: ignore[arg-type]
