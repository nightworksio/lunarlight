"""What the byte ranges say beside the vectors: how a range is written, and
what a request written wrong is refused with."""

from __future__ import annotations

from typing import Any

import pytest

from lunarlight.http import MOST_RANGES, ByteRange, answer_range, received_range, write_range
from lunarlight_native import _native
from lunarlight_testing import tables


def test_a_range_is_written_as_a_range_writes_it() -> None:
    assert str(ByteRange(first=100)) == "100-"
    assert str(ByteRange(first=0, last=99)) == "0-99"
    assert str(ByteRange(suffix=500)) == "-500"
    assert write_range([ByteRange(first=0, last=0), ByteRange(suffix=500)]) == "bytes=0-0, -500"


def test_the_most_ranges_are_the_crate_s() -> None:
    assert tables("http")["RANGE"]["MOST_RANGES"] == MOST_RANGES


def test_a_request_written_wrong_is_refused() -> None:
    with pytest.raises(ValueError, match="1 to"):
        write_range([])
    with pytest.raises(ValueError, match="64 bits"):
        write_range([ByteRange(first=2**64)])
    with pytest.raises(ValueError, match="no Range of one range"):
        received_range(ByteRange(first=2**64), 206, [])
    with pytest.raises(ValueError, match="64 bits"):
        answer_range("GET", [], 2**64)


def test_the_engine_is_handed_the_range_of_a_request_and_no_other_header(monkeypatch: pytest.MonkeyPatch) -> None:
    handed: list[str] = []
    answer = _native.http_answer_range

    def answering(*given: Any) -> str:
        handed.extend(str(one) for one in given)
        return answer(*given)

    monkeypatch.setattr(_native, "http_answer_range", answering)
    headers = [("Authorization", "before-it"), ("RANGE", "bytes=0-1"), ("X-Key", "behind-it")]
    assert answer_range("GET", headers, 10).status == 206
    assert "bytes=0-1" in "".join(handed)
    for other in ("before-it", "behind-it"):
        assert other not in "".join(handed)
