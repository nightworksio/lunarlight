# openid

An OpenID Connect ID token, or another signed token that says who
presented it, checked against the rules you state, in Go, with the engine
of the Rust crate `lunarlight-openid`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/openid"
	"github.com/nightworksio/lunarlight-go/secret"
)

rules := openid.Rules{
	Issuers:   []string{"https://accounts.example"},
	Audiences: []string{"my-client-id"},
}.WithNonce(session.Nonce)
token, err := openid.Check(ctx, secret.New(idToken), jwks, rules, time.Now)
```

`Check` holds a token to its `Rules` with the issuer's keys, as it
publishes them, and answers the `IDToken` it accepts: its `Issuer()`,
`Subject()` and `Claim(ctx, name)`, and its `ID()` and `Until()`, which a caller
that takes each token once keeps it by.

- What narrows the tokens accepted is stated by a method that takes a
  value: `WithParty`, `WithNonce`, `WithAccessToken`, `WithCode`,
  `WithMaxAge`, `WithLifetime` and `WithClaim`.
- `Screen` holds a token to the same rules with no key, and names the
  issuer and the key it names, for a caller that fetches the issuer's keys
  for each token. Nothing is proven until it is checked whole.
- `IsAlgorithm` answers whether a token is checked with an algorithm, as
  JWS names it.

Every check reads the time through its clock, a `func() time.Time`, which
is asked once, to the millisecond, cut down, and is the host's clock where
it is nil. `Until()` is cut up to the millisecond.

A refusal is a `*RefusedError`, by a `Reason` every language shares, with
`What` it is about and the `Timing` that is not accepted. The token, the
nonce, the access token and the code are each a `secret.Secret`, so
nothing prints them, and an `IDToken` is shown by its issuer alone.

The [`webhook`](../webhook/README.md) package checks the token Microsoft's
Bot Framework sends under these rules, and takes a token once as it takes a
delivery.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/openid/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
