# LunarlightHTTP

Byte ranges of HTTP (RFC 9110, section 14): a part of a file asked for, what
a server answered held to what was asked, and a request for a part
answered.

```swift
import LunarlightHTTP

// Go on with a download of which 4096 bytes are there.
let asked = ByteRange.from(4096)
request.setValue(try asked.header(), forHTTPHeaderField: "Range")

let part = try ContentRange.received(asked, status: status, headers: headers)
// part is nil where the server sent the file whole: begin again.
```

A `PartError` says why an answer is not the part that was asked for, and a
`ByteRangeError` where a header cannot be read. `RangeAnswer` is a server's
side: the status, the `Content-Range` and the bytes to send.

The rest of the crate `lunarlight-http` is not here: Foundation has a URL
and a client of its own.

Every answer is the engine's, the Rust crate `lunarlight-http`, and `swift
test` holds the module to the vectors of `vectors/http/range/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
