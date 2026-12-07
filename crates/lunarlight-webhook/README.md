# lunarlight-webhook

Layer 2, engines: verifying that a webhook came from who it says.

Every vendor signs its deliveries a little differently, and an integration
that carries its own verifier has its own mistakes to make: a comparison
that is not constant-time, a timestamp nobody checks, a replay nobody
notices. Here a vendor is a row in a catalogue, and one verifier reads the
row. A refusal says why, and never which byte was wrong.

What is here:

- `verify`, with the rows of `vendors` or a `Scheme` made for a
  vendor that has none, and the `Keys` that are active now.
  `verify_sent` is for the vendors that sign the address as well.
- `Verified`, which says what was proven. Some vendors sign nothing and
  send a token both sides know, and `ProofKind` tells the two apart.
- `Seen`, the port `Verified::once` refuses a replay through, with
  `DynSeen` for the caller that needs it as a trait object.
- `openid`, for the vendors that send a signed token, and for any
  `OpenID` Connect ID token, held to the rules its caller states.

- With the `sign` feature, which is off by default, `sign`: the
  sending side, a delivery signed under a scheme as its vendor signs
  one, which `verify` accepts with the same key.

Nothing here reads a clock or fetches a key: the caller hands over both.

The PHP and TypeScript implementations answer the same cases, in
`vectors/webhook/`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
