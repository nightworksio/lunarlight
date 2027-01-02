# token

Short signed tokens, random tokens, one-time codes and TOTP in Go, with the
engine of the Rust crate `lunarlight-token`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/token"

key := token.JWK("k1", secret.New(jwk))
minted, err := token.MintToken(ctx, key, token.Mint{Purpose: "invite", Lasts: 86400}, time.Now(), nonce)
claims, err := token.Read(ctx, minted.Token, []token.Key{key}, token.Expect{Purpose: "invite"}, time.Now())

sent, err := token.NewCodes(secret.New(codeKey), 0).Mint(ctx, "sign-in", "ada", drawn)
totp, err := token.FromBase32(ctx, shared)
step, held, err := totp.Check(ctx, time.Now(), typed, &lastStep)
```

`MintToken` signs a token for one purpose under a key of HMAC or Ed25519, its
JWK or the PEM of a private key, and `Read` holds one to a ring of keys, its
purpose, issuer and audience at the instant it is handed. `Random` draws a
token of random bytes alone, kept by `HashOf` and held to it by `HashHolds`.
The instant is read to the millisecond, cut down.

`Codes` mints a one-time code for a purpose and a subject and keeps it by an
HMAC. `Totp` works out and checks the codes an authenticator app shows, and
writes the `otpauth://` address the app reads.

Every key, token and code is a `secret.Secret`: it crosses to the engine as
the library's secret handle, never as text, and one the engine makes comes
back as one. Random bytes are the caller's to draw, as a component reads no
source of its own.

What the engine refuses is an `*Error`, whose `Kind` every language
shares.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/token/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
