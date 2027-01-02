# webauthn

Passkeys on the server in Go, with the engine of the Rust crate
`lunarlight-webauthn`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/webauthn"

party, err := webauthn.NewRelyingParty(ctx, configuration)
random := make([]byte, 32)
_, _ = rand.Read(random)
begun, err := party.BeginRegistration(ctx, webauthn.User{ID: handle, Name: "ada@example.org", DisplayName: "Ada"}, time.Now(), random, nil)
// Hand begun.Options to the browser, keep begun.Ceremony until it answers.
registered, err := party.FinishRegistration(ctx, begun.Ceremony, response, time.Now())
// Keep registered.Record; sign in later with BeginAuthentication and
// FinishAuthentication, and keep the record it answers in its place.
```

A `RelyingParty` is read from the JSON text of its configuration, and a
setting that cannot hold is refused as it is read. Each ceremony is begun
with a challenge drawn from random bytes the caller hands, as a component
reads no source of its own, and finished against the ceremony it began,
every signature checked by the engine. The instant either is asked at is read
to the millisecond, cut down.

A configuration, a ceremony, a credential record and a browser's response
are each the JSON text the crate reads and writes, kept byte for byte.
`Record` and `Ceremony` read one and write it again. No secret crosses: a
passkey's private half never leaves its authenticator.

What the engine refuses is an `*Error`, whose `Kind` every language shares,
in the order a ceremony is checked in. Apple's App Attest, Android's key
attestation and the metadata of authenticators are not carried here.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/webauthn/` the engine carries,
which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
