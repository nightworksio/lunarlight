# lunarlight-files-r2

Layer 3, edges, runtime adapter: the files port over a Cloudflare R2
bucket.

`R2Objects` is `lunarlight-files`' `Objects` over the binding a Worker
has to its bucket, and `R2Files` the files port kept in it, each
directory a marker, as `ObjectFiles` keeps them. It exists on
`wasm32-unknown-unknown`, beside the JavaScript host that has the
binding: anywhere else this crate is empty. A program that reaches R2
from elsewhere speaks its S3 API, through `lunarlight-files-s3`.

A read asks R2 for the object and reads its size before its body, so an
object larger than the read's bound is refused unread. A write is one
`put`, which R2 keeps whole or not at all.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
