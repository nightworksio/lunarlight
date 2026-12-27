# LunarlightCassette

HTTP exchanges recorded once and replayed in every test after, with the
credentials taken out before anything is written.

```swift
import LunarlightCassette

let replay = try Replay(try Cassette(text))
let response = try replay.send(Request("GET", "https://api.example/v1/notes"))
try replay.finish()     // throws Strayed where the test asked otherwise

let recorder = try Recorder { request in try await send(request) }
_ = try await recorder.send(request)
let file = try recorder.cassette().written()
```

`ReplayRules` says what of a request is matched. `Scrub` says which
credentials a recording is freed of, and one that is still in it stops the
recording.

Every answer is the engine's, the Rust crate `lunarlight-cassette`, and `swift
test` holds the module to the vectors of `vectors/cassette/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
