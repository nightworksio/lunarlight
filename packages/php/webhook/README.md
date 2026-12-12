# nightworksio/lunarlight-webhook

Verifies that a webhook delivery is from the vendor it says it is from, for
a catalogue of vendors. It answers as the Rust crate `lunarlight-webhook`
does, and the shared vectors in `vectors/webhook` hold both to that.
PHP 8.4 with `nightworksio/lunarlight-secret`,
`nightworksio/lunarlight-crypto`, which reads an issuer's keys, and
`nightworksio/lunarlight-crypto-rustcrypto`, which signs and checks an
Ed25519 signature as strictly as the Rust crate. Composer suggests two
extensions, each needed only where it is used, and a call that needs one
that is missing fails with PHP's own error for the missing function:

- `ext-sodium`, to verify and to sign for the vendors that use Ed25519,
  such as Discord and Standard Webhooks' asymmetric scheme;
- `ext-openssl`, to verify a delivery that carries a signed token.

```php
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;

$webhook = new Verifier(Vendor::Stripe, Secret::named('STRIPE_WEBHOOK_SECRET', $signingSecret));

try {
    $verified = $webhook->verify(getallheaders(), file_get_contents('php://input'));
    $verified->once($seen, new DateTimeImmutable('+1 day'));
} catch (Refused $refused) {
    http_response_code(401); // the same answer for every refusal
}
```

- A `Vendor` is a row of the catalogue, by the name it has in every
  language. A `Scheme` describes a vendor that is not in it.
- A key is a `Secret`, which no dump, log or serialiser writes out, and a
  plain string is refused by the type. A `Key` is a secret with the id the
  vendor tells its keys apart by.
- A `Verifier` takes every key that is active now, so a key is replaced
  without refusing a delivery. The body is the one that was received, byte
  for byte. A vendor that signs the address is told it with a `Sent`.
- `Verified` says what was proven, as a `Proof`: some vendors sign
  nothing and send a token both sides know. `once` refuses a replay
  through `Seen`, an interface over the application's own store. Where the
  store fails, the refusal says so without what the store's own error
  quoted, which may be the address it connects with.
- A `Refused` says why in words an operator can act on, and never which
  byte differed or what was presented. Its `Reason` is the same word in
  every language, and so is its `Timing`, which of a delivery's times is
  not accepted, which this package's own code does not tell apart: it
  leaves it null.
- `OpenId` verifies a delivery that carries a signed token, such as Google
  Pub/Sub push, against the issuer's keys, which are the caller's to fetch
  and keep, read as a `JwkSet` of `nightworksio/lunarlight-crypto`: a key
  it cannot read is passed over, and a token that names one is refused as
  `unusable_key`. The token is read by that package's `Compact`.
  `OpenId::keys` reads such a set from its text, and refuses one that
  cannot be read as `unusable_key`.
- `IdTokenRules::check` checks an OpenID Connect ID token against the
  rules its caller states: its signature first (`Algorithm::RsaPkcs1Sha256`
  or `Algorithm::Ed25519` of the crypto package), then its
  issuer, its audiences and party, its times, how long ago the user signed
  in, its nonce, and a pattern for each claim named. The `IdToken` it
  answers shows its issuer and nothing it says of whom.
- `Psr\VerifyWebhook` is a PSR-15 middleware that lets a verified delivery
  through and answers every other request with the same empty 401.
- `Signer` is the sending side: it writes the headers that sign a delivery
  as the vendor of its scheme would, which a `Verifier` with the same key
  accepts at the same time. A tool that sends webhooks of its own signs
  them with a general scheme, such as `Scheme::stamped` or
  `Vendor::StandardWebhooks`; a test signs one as a vendor would. A scheme
  that signs with Ed25519 takes a `PrivateKey`, the PEM of its PKCS#8 as a
  `Secret`, read when it is made: one that cannot be read is refused there
  with a `KeyError` of `lunarlight-crypto`. It needs `ext-sodium` to sign
  with it. An `Unsigned` says why a
  delivery cannot be signed, with its `UnsignedReason`, the same word in
  every language.

Nothing shows a key, a token or an address: every parameter that may carry
one is a `SensitiveParameter`, and no object that holds one can be dumped
or serialised with it.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
