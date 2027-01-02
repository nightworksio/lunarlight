"""What a playlist says beside the vectors: an address in pieces, the
secret of which crosses beside the request, and what a request written
wrong is refused with."""

from __future__ import annotations

import pytest

from lunarlight.hls import HlsError, every, read, rewrite, rewrite_every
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


def test_every_address_of_what_is_no_playlist_is_replaced() -> None:
    text = b'#EXT-X-NEW:uri="new"\nseg.ts\n'
    assert [address["reference"] for address in every(text)] == ["new", "seg.ts"]
    replaced = rewrite_every(text, [SecretText(["app://new?t=", Secret(TOKEN)]), None])
    assert replaced == f'#EXT-X-NEW:uri="app://new?t={TOKEN}"\nseg.ts\n'
    with pytest.raises(HlsError) as refused:
        every(b"\xff")
    assert refused.value.kind == "encoding"
    with pytest.raises(ValueError, match="addresses"):
        rewrite_every(text, [])


def test_what_is_written_wrong_is_refused() -> None:
    with pytest.raises(HlsError) as refused:
        read(b"hush")
    assert refused.value.kind == "not_a_playlist"
    with pytest.raises(ValueError, match="addresses"):
        rewrite(PLAYLIST, [])
    with pytest.raises(ValueError, match="variables"):
        read(PLAYLIST, imported=[("a", "1"), ("a", "2")])
