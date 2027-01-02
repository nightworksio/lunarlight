"""The formats a file may be in, each by the name it has in every language."""

from __future__ import annotations

import pytest

from lunarlight.statement import format, formats


def test_each_format_is_named_by_its_own_name() -> None:
    names = formats()
    assert names
    assert [format(name) for name in names] == names


def test_a_format_there_is_not_is_refused_in_the_crate_s_words() -> None:
    with pytest.raises(ValueError, match="camt"):
        format("camt")
