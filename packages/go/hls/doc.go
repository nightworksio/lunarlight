// Package hls reads HLS playlists within limits and writes them again with
// their addresses replaced, with the engine of the Rust crate
// lunarlight-hls.
//
// [Read] answers a playlist's kind, version, tags, addresses, skipped
// lines and variables, each as the engine writes it. [Rewrite] writes the
// playlist again with each address replaced by the entry at its place, or
// kept where the entry is nil, and every other byte as it was. [Every] and
// [RewriteEvery] do so for every address a player might find in a text that
// need not be a playlist. [Value] reads an attribute's value by each type it
// reads as.
//
// The address a playlist was fetched from is a [secret.Text], as a signed
// one carries a credential: each secret in it crosses to the engine as the
// library's secret handle, never as text. The addresses read are the
// playlist's own words, resolved, so a signed one is answered with its
// signature: log none of them. A playlist the engine does not read is an
// [*Error], whose kind every language shares, with the line it is about and
// the byte it is at, and nothing of the playlist.
//
// [secret.Text]: https://pkg.go.dev/github.com/nightworksio/lunarlight-go/secret#Text
package hls
