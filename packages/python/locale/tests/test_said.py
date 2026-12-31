"""A failure says what its engine's error said in no language, by the id of
its message, and withholds each private argument."""

from __future__ import annotations

import pytest

from lunarlight_native import Failure, _native, failed


def test_a_failure_says_its_message_by_id_and_withholds_what_is_private() -> None:
    with pytest.raises(Failure) as refused:
        _native.Tag.parse(b"en-$")
    said = failed(refused.value)
    assert said.kind == "malformed"
    assert said.said == {"id": "locale.tag.malformed", "arguments": {"subtag": None}}


def test_a_failure_said_in_words_alone_says_nothing_besides() -> None:
    assert failed(Failure('{"kind": "k", "message": "m", "detail": {}}')).said is None
    assert failed(Failure('{"kind": "k", "message": "m", "detail": {}}', None)).said is None
