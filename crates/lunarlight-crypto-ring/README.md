# lunarlight-crypto-ring

The ports of `lunarlight-crypto` carried out with ring.

`Ring` signs, verifies and seals. It builds natively, and for
`wasm32-wasip2` where the C compiler knows that target; ring's own random
numbers come from the host through `getrandom`. Every future it answers
with is ready at once: ring does its work on the calling thread.

RSA keys are taken from 2048 to 8192 bits, which is what ring signs and
verifies with; a key outside that range is `CryptoError::Refused`
rather than a signature that does not hold. An Ed25519 key is read
without checking a public key it may carry against its seed, as ring's
`from_pkcs8_maybe_unchecked` reads it, since most keys carry none.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
