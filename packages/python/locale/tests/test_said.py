"""A failure says what its engine's error said in no language, by the id of
its message, and withholds each private argument."""

from __future__ import annotations

import pytest

from lunarlight_native import Failure, _native, failed

_MALFORMED = {"id": "locale.tag.malformed", "arguments": {"subtag": None}}
"""What a tag with a character no subtag has is said as."""


def test_a_failure_says_its_message_by_id_and_withholds_what_is_private() -> None:
    with pytest.raises(Failure) as refused:
        _native.Tag.parse(b"en-$")
    assert refused.value.said == _MALFORMED
    said = failed(refused.value)
    assert said.kind == "malformed"
    assert said.said == _MALFORMED


def test_a_failure_said_in_words_alone_says_nothing_besides() -> None:
    assert Failure('{"kind": "k", "message": "m", "detail": {}}').said is None
    assert failed(Failure('{"kind": "k", "message": "m", "detail": {}}')).said is None
    assert failed(Failure('{"kind": "k", "message": "m", "detail": {}}', None)).said is None
