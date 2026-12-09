# @nightworksio/lunarlight-crypto-rustcrypto

Ed25519 signed and verified with WebCrypto, as strictly as the Rust crate
`lunarlight-crypto-rustcrypto` checks it, and keys agreed and push messages
sealed with it, byte for byte as that crate writes them, for the keys
`@nightworksio/lunarlight-crypto` reads. It depends on that package and on
`@nightworksio/lunarlight-bytes`, and on nothing of Node's, so it runs in a
Worker as it does in Node.

```ts
import { PrivateKey, PublicKey } from '@nightworksio/lunarlight-crypto';
import { ed25519Signed, ed25519Verifies } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret } from '@nightworksio/lunarlight-secret';

const key = PrivateKey.fromPem(Secret.named('WEBHOOK_KEY', pem));
const signature = await ed25519Signed(key, message); // undefined for a key of another kind

const published = PublicKey.fromPem(pem);
await ed25519Verifies(published, message, signature);
```

- `ed25519Verifies` refuses what a strict verifier refuses, before WebCrypto
  is asked: a key or a signature's point of small order, and a coordinate
  that is not reduced (`ed25519Weak`). RFC 8032 lets a verifier take them,
  and each lets one signature fit more than one message.
- `ed25519Signed` signs with the seed the key exposes, and wipes the copies
  it signed with.
- `agreed` is ECDH on P-256, the `x` coordinate of the point two keys make,
  answered as a `SharedKey`, and `agreementPublic` a scalar's point; a point
  off the curve and a scalar that is zero or not below its order are
  `refused`.
- `sealPush` seals a Web Push message for a `Subscription` as RFC 8291 has
  it, in RFC 8188's `aes128gcm` coding, with the padding asked for, and
  `openPush` opens one for a browser's key and `auth` secret; `sealCoded`
  and `openCoded` are the coding alone, under keying material. Each throws
  a `CryptoError` of the kind Rust names: `too_long` past 3993 bytes,
  `refused`, `unsealable`, `unsealed`, or `uncodable` for a record size
  below 18 or a key id past 255 bytes. A message key and a salt are drawn
  from `crypto.getRandomValues` unless a source of bytes is handed in, as a
  test does.

```ts
import { Subscription } from '@nightworksio/lunarlight-crypto';
import { sealPush } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret } from '@nightworksio/lunarlight-secret';

const to = Subscription.fromBase64url(keys.p256dh, Secret.named('PUSH_AUTH', keys.auth));
const body = await sealPush(to, new TextEncoder().encode('{"wake":true}'), 32);
// POST body to the endpoint with `Content-Encoding: aes128gcm`
```

The crypto package keeps what reads a key and names an algorithm; this one
is what signs and verifies with a key, as the Rust adapter is beside the
core crate. Its answers are the Ed25519 cases of `vectors/crypto/verify/`
and every case of `agree/`, `agreement-public/`, `push-seal/`, `push-open/`,
`coded-seal/` and `coded-open/`, here and inside workerd. Its budget is
2,500 bytes.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
