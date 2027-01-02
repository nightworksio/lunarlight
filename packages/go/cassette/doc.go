// Package cassette reads, scrubs, replays and records cassettes of HTTP
// exchanges, with the engine of the Rust crate lunarlight-cassette: a
// recording made through the caller's own client, scrubbed of every
// credential before it is handed over, and played back to a test.
//
// A cassette's credentials never cross as text: every secret a request
// carries is a [secret.Secret], and what a recorder hands over is scrubbed
// and refused, as `leak`, while a secret it sent or was told of is still in
// it, escaped or in any of redact's spellings.
package cassette
