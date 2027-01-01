"""Every exception a package raises is a :class:`lunarlight_native.Refusal`,
so that one handler catches any of them and matches on its ``kind``, the
name every language shares."""

from __future__ import annotations

import importlib
import inspect

import pytest

from lunarlight_native import Fault, Refusal

PACKAGES = (
    "cassette",
    "cloudevents",
    "doctor",
    "egress",
    "hls",
    "http",
    "locale",
    "messageformat",
    "openid",
    "problem",
    "redact",
    "schedule",
    "secret",
    "session",
    "statement",
    "token",
    "trace",
    "webauthn",
    "webhook",
)


def _exceptions() -> list[type[BaseException]]:
    found: dict[str, type[BaseException]] = {}
    for package in PACKAGES:
        module = importlib.import_module(f"lunarlight.{package}")
        for _, held in inspect.getmembers(module, inspect.isclass):
            if issubclass(held, BaseException) and held.__module__.startswith("lunarlight."):
                found[f"{held.__module__}.{held.__qualname__}"] = held
    return list(found.values())


def test_every_exception_of_a_package_is_a_refusal() -> None:
    exceptions = _exceptions()
    assert len(exceptions) > 20
    for exception in exceptions:
        assert issubclass(exception, Refusal), exception


def test_a_refusal_holds_its_kind_and_says_its_message() -> None:
    refused = Refusal("not_json", "the text is not JSON")
    assert (refused.kind, str(refused)) == ("not_json", "the text is not JSON")


def test_a_fault_is_a_refusal_of_kind_fault() -> None:
    fault = Fault("the library broke off where it panicked")
    assert isinstance(fault, RuntimeError)
    assert (fault.kind, str(fault)) == ("fault", "the library broke off where it panicked")


@pytest.mark.parametrize(
    ("package", "name", "kind"),
    [("redact", "TooMany", "too_many"), ("redact", "Leak", "leak"), ("problem", "OutOfRange", "out_of_range")],
)
def test_a_refusal_of_one_kind_says_it(package: str, name: str, kind: str) -> None:
    made = getattr(importlib.import_module(f"lunarlight.{package}"), name)("said")
    assert isinstance(made, Refusal)
    assert isinstance(made, ValueError)
    assert (made.kind, str(made)) == (kind, "said")
