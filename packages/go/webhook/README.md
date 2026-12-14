# webhook

Verifying a webhook's delivery and accepting it once, checking an OpenID
Connect ID token, and signing a delivery as its vendor would, in Go, with
the engine of the Rust crate `lunarlight-webhook`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

verified, err := webhook.Verify(webhook.Delivery{
	Body:    body,
	Headers: webhook.HeadersOf(request.Header),
	Keys:    []webhook.Key{webhook.NewKey(secret.NewNamed("STRIPE_WEBHOOK", signingSecret))},
	Now:     time.Now(),
	Vendor:  "stripe",
})
verified, err = verified.Once(store, time.Now().Add(24*time.Hour))
```

`Verify` holds a delivery to its vendor's scheme, one of `Vendors()` or a
`Scheme` of your own (`BodyScheme`, `StampedScheme`, `TokenScheme`), with
the key it is signed with, at the instant you read from your own clock, and
answers what is `Verified`; `Verified.Once` accepts it once, asking your
`Seen` store whether it has seen it, in one step. `VerifyToken` checks a
token pushed to you, such as Google's, `CheckIDToken` an ID token against
the `IDTokenRules` you state, with `ScreenIDToken` to read which key it
names before you fetch the issuer's keys, `CheckBotFramework` the token
Microsoft's Bot Framework sends with an activity, and `Sign` writes the
headers that sign a delivery as its vendor would.

A refusal is a `*RefusedError`, by a `Reason` every language shares, with
`What` it is about and the `Timing` that is not accepted; one that could
not be kept unwraps to what your store said. A key is a `Key` or a
`PrivateKey` made from a `secret.Secret`, and is shown as that secret's
redaction wherever Go shows a value. Every answer is the engine's, the
answer of the Rust crate and every other language's package to the cases of
`vectors/webhook/`, which `go test` runs, signing every delivery again to
the same answer.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
