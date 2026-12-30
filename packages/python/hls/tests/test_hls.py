"""What a playlist says beside the vectors: an address in pieces, the
secret of which crosses beside the request, and what a request written
wrong is refused with."""

from __future__ import annotations

import pytest

from lunarlight.hls import HlsError, read, rewrite
from lunarlight.secret import Secret, SecretText

PLAYLIST = b"#EXTM3U\n#EXTINF:6,\nseg.ts\n"
TOKEN = "hunter2-not-a-real-token"


def test_an_address_in_pieces_is_resolved_with_its_secret() -> None:
    signed = SecretText(["https://a.example/show/main.m3u8?t=", Secret(TOKEN)])
    found = read(PLAYLIST, address=signed)
    assert found.addresses[0]["resolved"] == "https://a.example/show/seg.ts"
    assert read(PLAYLIST, address="https://a.example/x/main.m3u8").addresses[0]["resolved"] == (
        "https://a.example/x/seg.ts"
    )


def test_an_address_is_replaced_plain_or_in_pieces() -> None:
    assert rewrite(PLAYLIST, [None]) == PLAYLIST.decode()
    assert "app://seg" in rewrite(PLAYLIST, ["app://seg"])
    replaced = rewrite(PLAYLIST, [SecretText(["app://seg?t=", Secret(TOKEN)])])
    assert f"app://seg?t={TOKEN}" in replaced


def test_what_is_written_wrong_is_refused() -> None:
    with pytest.raises(HlsError) as refused:
        read(b"hush")
    assert refused.value.kind == "not_a_playlist"
    with pytest.raises(ValueError, match="addresses"):
        rewrite(PLAYLIST, [])
    with pytest.raises(ValueError, match="variables"):
        read(PLAYLIST, imported=[("a", "1"), ("a", "2")])
