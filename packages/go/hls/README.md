# hls

HLS playlists in Go, with the engine of the Rust crate `lunarlight-hls`,
embedded in the module `github.com/nightworksio/lunarlight-go`: one read
within limits, every address in it found and resolved, and the playlist
written again with addresses replaced and every other byte as it was.

```go
import "github.com/nightworksio/lunarlight-go/hls"

address := secret.TextOf(secret.Plain("https://media.example/show/main.m3u8?token="), secret.Of(signature))
playlist, err := hls.Read(ctx, data, hls.Options{Address: &address})
written, err := hls.Rewrite(ctx, data, hls.Options{Address: &address}, replace) // nil keeps an address
```

`Read` answers a playlist's kind, version, tags, addresses, skipped lines
and variables, each as the engine writes it. `Rewrite` writes it again
with each address replaced by the entry at its place, or kept where the
entry is nil. `Every` and `RewriteEvery` do so for every address a player
might find in a text that need not be a playlist, for a proxy whose player
takes what `Read` refuses.

`Value` reads an attribute's value by each type it reads as. `Limits` lowers or raises the bytes, the lines and the expansion a
playlist is read within.

The address a playlist was fetched from is a `secret.Text`, as a signed
one carries a credential: each secret in it crosses to the engine as the
library's secret handle, never as text. The addresses read are the
playlist's own words, resolved, so a signed one is answered with its
signature: log none of them.

A playlist the engine does not read is an `*Error`, whose `Kind` every
language shares, with the `Line` it is about and the byte it is `At`, and
nothing of the playlist.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/hls/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
