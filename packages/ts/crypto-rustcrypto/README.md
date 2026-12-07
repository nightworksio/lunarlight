# @nightworksio/lunarlight-crypto-rustcrypto

Ed25519 signed and verified with WebCrypto, as strictly as the Rust crate
`lunarlight-crypto-rustcrypto` checks it, for the keys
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

The crypto package keeps what reads a key and names an algorithm; this one
is what signs and verifies with a key, as the Rust adapter is beside the
core crate. Its answers are the Ed25519 cases of `vectors/crypto/verify/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
