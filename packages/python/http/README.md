# lunarlight-http

Byte ranges in Python, with the engine of the Rust crate `lunarlight-http`,
reached through `lunarlight-native`: a `Range` written and read, a
`Content-Range` read, how a server answers a range, and what came back held
to what was asked.

```python
from lunarlight.http import ByteRange, received_range, write_range

write_range([ByteRange(first=1024)])  # 'bytes=1024-'
part = received_range(ByteRange(first=0, last=1023), 206, [("Content-Range", "bytes 0-1023/4096")])
part.first, part.last, part.complete  # (0, 1023, 4096)
```

A `ByteRange` is `first` and `last`, `first` alone for every byte from it
on, or `suffix` alone for the last so many bytes. `read_range` reads the
ranges a `Range` asks for, and `read_content_range` what a `Content-Range`
says; a field that cannot be read raises `RangeError`, with its `kind` and
the byte it is `at`.

`answer_range` says how a server answers a request for a whole of known
length: `200`, `206` with the part, or `416`. `received_range` holds an
answer to what was asked, and raises `PartError` by its `kind` where it is
not, so none of its body is used as the part.

Only the `Range` or the `Content-Range` is handed to the engine: another
header may hold a credential.

Every answer is the engine's, the answer of the Rust crate and of every
binding to the cases of `vectors/http/range/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
