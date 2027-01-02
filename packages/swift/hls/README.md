# LunarlightHLS

An HLS playlist read within limits, with every address in it found,
resolved and, where you say, replaced, so a player fetches each through you.

```swift
import LunarlightHLS

let playlist = try Playlist(bytes, from: "https://media.example/show/main.m3u8")
for address in playlist.addresses {
    print(address.role, address.line)
}
let text = try playlist.rewritten { address in
    address.resolved.map { "app-media://\(local(for: $0))" }
}
```

An address may carry a credential in its query, so a playlist and an
address are shown by their lines alone. A tag's attribute is an
`AttributeValue`, whose `readings()` says what it may be: a number, a
resolution, a list.

`EveryAddress` finds every address a player might, in a text that need not
be a playlist, and writes it again the same way. It is for a proxy whose
player takes what `Playlist` refuses.

`PlaylistLimits` bounds what is read; its empty form is the crate's
defaults. A refusal is a `PlaylistError`, with the line and the byte.

Every answer is the engine's, the Rust crate `lunarlight-hls`, and `swift
test` holds the module to the vectors of `vectors/hls/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
