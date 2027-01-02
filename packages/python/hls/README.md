# lunarlight-hls

HLS playlists in Python, with the engine of the Rust crate `lunarlight-hls`,
reached through `lunarlight-native`: one read within limits, every address
in it found and resolved, and the playlist written again with addresses
replaced and every other byte as it was.

```python
from lunarlight.hls import read, rewrite
from lunarlight.secret import Secret, SecretText

address = SecretText(["https://media.example/show/main.m3u8?token=", Secret(token)])
playlist = read(data, address=address)
[found["resolved"] for found in playlist.addresses]
rewrite(data, [f"app://segment/{n}" for n, _ in enumerate(playlist.addresses)], address=address)
```

`read` answers a playlist's kind, version, tags, addresses, skipped lines
and variables, each as the engine writes it. The address a playlist was
fetched from is plain text or a `SecretText`, as a signed one carries a
credential: each secret in it is handed to the engine beside the request,
never written into it. The addresses read are the playlist's own words,
resolved, so a signed one is answered with its signature: log none of them.

`rewrite` writes the playlist again with each address replaced by the
entry at its place, or kept where the entry is `None`. `every` and
`rewrite_every` do so for every address a player might find in a text that
need not be a playlist, for a proxy whose player takes what `read` refuses.

`value` reads an attribute's value by each type it reads as. `Limits` lowers
or raises the bytes, the lines and the expansion a playlist is read within.

A playlist the engine does not read raises `HlsError`, whose `kind` every
language shares, with the `line` it is about and the byte it is `at`, and
nothing of the playlist.

Every answer is the engine's, the answer of the Rust crate and of every
binding to the cases of `vectors/hls/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
