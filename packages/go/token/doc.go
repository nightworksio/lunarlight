// Package token is short signed tokens for a purpose, a token of random
// bytes alone and its hash, one-time codes and TOTP codes, with the engine
// of the Rust crate lunarlight-token.
//
// [MintToken] signs a token for one purpose under a [Key], and [Read] holds one
// to the keys of a ring, its purpose, its issuer and its audience at the
// instant it is handed, read to the millisecond, cut down. [Random] draws a token of random bytes alone, kept
// by its [HashOf]. [Codes] mints a one-time code for a purpose and a
// subject and keeps it by an HMAC, and [Totp] works out and checks the
// codes an authenticator app shows.
//
// Every key, token and code is a credential, a [secret.Secret]: it crosses
// to the engine as the library's secret handle, never as text, and one the
// engine makes comes back as one. Random bytes are the caller's to draw,
// as a component reads no source of its own. What the engine refuses is an
// [*Error], whose kind every language shares.
//
// [secret.Secret]: https://pkg.go.dev/github.com/nightworksio/lunarlight-go/secret#Secret
package token
