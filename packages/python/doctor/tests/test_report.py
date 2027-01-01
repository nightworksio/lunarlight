"""What a report says beside its renderings: its status and its exit code,
that no rendering and no part shows a secret, the application's own object,
and that what is written in two languages is the same in both."""

from __future__ import annotations

import json

import pytest

from lunarlight.doctor import FAILURES, GRADED, STEP_SUMMARY, Check, Evidence, ExitCodes, Location, Report, Status
from lunarlight.secret import Secret, SecretText
from lunarlight_testing import tables

VALUE = "hunter2-not-a-real-password"


def found(status: Status) -> Check:
    return Check(status.value, status.value.title(), status, "What.", "Means.", "Todo.")


def test_the_constants_are_the_crate_s() -> None:
    crate = tables("doctor")
    assert crate["STEP_SUMMARY"] == STEP_SUMMARY
    assert [status.value for status in Status] == crate["STATUSES"]
    assert crate["EXIT_CODES"] == {"FAILURES": FAILURES._asdict(), "GRADED": GRADED._asdict()}
    assert json.loads(Report("doctor", []).json())["version"] == crate["VERSION"]


def test_the_status_is_the_worst_and_the_exit_code_its() -> None:
    checks: list[Check] = []
    seen = [(Report("doctor", []).status, 0)]
    for status in (Status.SKIP, Status.OK, Status.WARN, Status.FAIL):
        checks.append(found(status))
        report = Report("doctor", checks)
        seen.append((report.status, report.exit_code(ExitCodes(warn=3, fail=4))))
    assert seen == [(Status.SKIP, 0), (Status.SKIP, 0), (Status.OK, 0), (Status.WARN, 3), (Status.FAIL, 4)]
    assert Report("doctor", [found(Status.WARN)]).exit_code() == 0
    assert Report("doctor", [found(Status.FAIL)]).exit_code() == 1
    with pytest.raises(ValueError, match="larger than the engine counts"):
        report.exit_code(ExitCodes(warn=0, fail=256))


def test_no_rendering_and_no_part_shows_a_secret() -> None:
    password = Secret.named("CACHE_PASSWORD", VALUE)
    url = SecretText(["redis://cache:", password, "@cache.example:6379"])
    check = Check(
        "cache.url",
        "The cache's address",
        Status.WARN,
        "The cache is reached without TLS.",
        "Its password crosses the network in the clear.",
        "Use rediss:// in cache.url.",
        Location("app.toml", 9),
        [Evidence("cache.url", url), Evidence("password", password), Evidence("never held")],
    )
    report = Report("acme doctor", [check])
    for shown in (
        repr(check),
        repr(report),
        report.text(),
        report.json(),
        report.github(),
        report.markdown(),
        report.sarif(),
        report.code_quality(),
        report.annotations(),
    ):
        assert VALUE not in shown
    assert "redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example:6379" in report.text()


def test_the_application_s_object_is_kept_and_what_is_none_is_refused() -> None:
    report = Report("doctor", [], extension='{ "zone": "eu west" }')
    assert report.json().endswith(',"extension":{"zone":"eu west"}}')
    for extension in ("[]", '{"a":1,"a":2}', "hunter2"):
        with pytest.raises(ValueError, match="extension") as refused:
            Report("doctor", [], extension=extension)
        assert "hunter2" not in str(refused.value)


def test_a_name_that_is_no_utf_8_is_still_reported() -> None:
    name = b"caf\xe9.toml".decode("utf-8", "surrogateescape")
    check = Check("file", name, Status.FAIL, name, name, name, Location(name), [Evidence(name, name)])
    text = Report(name, [check]).json()
    assert text.count("caf\ufffd.toml") == 8
    assert "\\ud" not in text
