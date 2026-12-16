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
answers what is `Verified`.

- `Verified.Once` accepts it once, asking your `Seen` store whether it has
  seen it, in one step, and `Verified.Release` asks it to forget one whose
  handling failed, so its sender's retry is accepted.
- A `Delivery`'s `Tolerance` narrows or widens how far its signed time is
  accepted from `Now`, to at most `MostTolerance` (20 minutes).
- Its `MostSignatures` refuses one that carries more signatures than it as
  `Malformed`, to at most `MostSignatures` (16); without it the first 16
  are tried and the rest passed over.

Beside `Verify`:

- `VerifyToken` checks a token pushed to you, such as Google's;
- `CheckIDToken` checks an ID token against the `IDTokenRules` you state,
  with `ScreenIDToken` to read which key it names before you fetch the
  issuer's keys;
- `CheckBotFramework` checks the token Microsoft's Bot Framework sends with
  an activity;
- `BotFrameworkEndorsement` names the keys of its set endorsed for a
  channel and those passed over, whose `PassesOver` tells a token signed by
  a key published for another channel from one signed by a key not
  published at all;
- `Sign` writes the headers that sign a delivery as its vendor would.

A refusal is a `*RefusedError`, by a `Reason` every language shares, with
`What` it is about and the `Timing` that is not accepted; one that could
not be kept unwraps to what your store said. A key is a `Key` or a
`PrivateKey` made from a `secret.Secret`, and is shown as that secret's
redaction wherever Go shows a value.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/webhook/`, which `go test` runs,
signing every delivery again to the same answer.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
