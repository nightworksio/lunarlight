// Package session is a cookie session's core, with the engine of the Rust
// crate lunarlight-session: the opaque id a browser holds and the key the
// store keeps it under, where a session stands against its idle and
// absolute limits, and the check that a request which changes something
// was sent by the application's own pages.
//
// [Draw] draws a new session's id from random bytes the caller hands, as a
// component reads no source of its own, and answers it as a
// [secret.Secret] beside its key. [Key] keys the id a cookie presents and
// [ReadKey] reads a kept key back. [StandingOf] says where a session
// stands, each of its times read to its whole second, cut down, and [Check]
// whether a request may change something.
//
// A cookie's id and a form's tokens are credentials: they cross to the
// engine as the library's secret handles, never as text. What the engine
// refuses is an [*Error], whose kind every language shares.
//
// [secret.Secret]: https://pkg.go.dev/github.com/nightworksio/lunarlight-go/secret#Secret
package session
