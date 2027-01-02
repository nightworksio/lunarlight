"""Every exception a package raises is a :class:`lunarlight_native.Refusal`,
so that one handler catches any of them and matches on its ``kind``, the
name every language shares."""

from __future__ import annotations

import importlib
import inspect

import pytest

from lunarlight_native import Failed, Failure, Fault, Refusal, Refusing, _native, error, require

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


def _failure(kind: str) -> Failure:
    return Failure(f'{{"kind": "{kind}", "message": "what it said", "detail": {{}}}}')


@pytest.mark.parametrize(("kind", "raised"), [("fault", Fault), ("request", ValueError), ("another", ValueError)])
def test_a_failure_of_no_kind_of_a_package_s_is_the_library_s_own(kind: str, raised: type[Exception]) -> None:
    made = error(_failure(kind), {})
    assert type(made) is raised
    assert str(made) == "what it said"


def _own(said: Failed) -> Refusal:
    return Refusal(said.kind, f"{said.message}, and no more")


@pytest.mark.parametrize(
    ("kind", "raised", "said"),
    [
        ("leak", Refusal, "what it said"),
        ("another", Refusal, "what it said, and no more"),
        ("fault", Fault, "what it said"),
        ("request", ValueError, "what it said"),
    ],
)
def test_a_failure_leaves_a_call_as_the_exception_of_its_kind(kind: str, raised: type[Exception], said: str) -> None:
    refusing = Refusing({"leak": lambda told: Refusal(told.kind, told.message)}, default=_own)
    for _ in range(2):
        with pytest.raises(Exception, match=f"^{said}$") as left, refusing:
            raise _failure(kind)
        assert type(left.value) is raised
        assert left.value.__suppress_context__


def test_what_python_does_not_hand_the_engine_is_refused_and_no_more() -> None:
    def client() -> None:
        raise OverflowError("the client's own")

    refusing = Refusing({})
    with pytest.raises(ValueError, match="a number is negative or larger than the engine counts"), refusing:
        _native.Learned("{}", -1)
    with pytest.raises(OverflowError, match="the client's own"), refusing:
        client()
    with pytest.raises(KeyError), refusing:
        raise KeyError("another")
    with refusing:
        made = _native.Learned("{}", 4)
    assert made.many() > 0


def test_a_package_is_refused_by_a_build_without_it_or_of_another_version() -> None:
    with pytest.raises(ImportError, match="is built without nothing"):
        require("nothing", "0.0.0")
    with pytest.raises(ImportError, match=r"and this package is 0\.0\.0-other"):
        require("secret", "0.0.0-other")
