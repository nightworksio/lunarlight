# nightworksio/lunarlight-crypto-rustcrypto

Ed25519 signed and verified with sodium, as strictly as the Rust crate
`lunarlight-crypto-rustcrypto` checks it, for the keys
`nightworksio/lunarlight-crypto` reads. PHP 8.4 with ext-sodium.

```php
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Secret\Secret;

$key = PrivateKey::fromPem(Secret::named('WEBHOOK_KEY', $pem));
$signature = Ed25519::signed($key, $message); // null for a key of another kind

$public = PublicKey::fromPem($published);
Ed25519::verifies($public, $message, $signature);
```

- `Ed25519::verifies` refuses what a strict verifier refuses, before sodium
  is asked: a key or a signature's point of small order, and a coordinate
  that is not reduced (`Ed25519::weak`). RFC 8032 lets a verifier take
  them, and each lets one signature fit more than one message.
- `Ed25519::signed` signs with the seed the key exposes, and wipes the copy
  it signed with.

The crypto package keeps what reads a key and names an algorithm; this one
is what signs and verifies with a key, as the Rust adapter is beside the
core crate. Its answers are the Ed25519 cases of `vectors/crypto/verify/`,
which the crypto package's runner asks of it.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
