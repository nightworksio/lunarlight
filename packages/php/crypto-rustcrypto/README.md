# nightworksio/lunarlight-crypto-rustcrypto

Ed25519 signed and verified with sodium, as strictly as the Rust crate
`lunarlight-crypto-rustcrypto` checks it, ECDSA signed with OpenSSL,
refusing a key as it refuses one, and keys agreed and push messages
sealed with OpenSSL, byte for byte as it writes them, for the keys
`nightworksio/lunarlight-crypto` reads. PHP 8.4 with ext-sodium and
ext-openssl.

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
- `Ecdsa::signed` signs with ECDSA on P-256 or P-384 over SHA-256 or
  SHA-384 (ES256, ES384, or the hash of the other curve) at the fixed
  length JWS writes, and answers nothing for a key off the algorithm's
  curve. OpenSSL signs with a private value whatever point is written
  beside it, so each signature is checked by that point before it is
  handed out, and a key whose point is not its own is `refused`, as the
  Rust adapter refuses it when it reads the key. A VAPID token is signed
  with it.
- `Agreement::agreed` is ECDH on P-256, the `x` coordinate of the point two
  keys make, and `Agreement::agreementPublic` a scalar's point; a point off
  the curve and a scalar that is zero or not below its order are
  `refused`.
- `Push::sealedPush` seals a Web Push message for a `Subscription` as RFC
  8291 has it, in RFC 8188's `aes128gcm` coding, with the padding asked
  for; `Push::openedPush` opens one for a browser's key and `auth` secret.
  `Push::sealedCoded` and `Push::openedCoded` are the coding alone, under
  keying material. Each throws a `CryptoError` of the kind Rust names:
  `too_long` past 3993 bytes, `refused`, `unsealable`, `unsealed`, or
  `uncodable` for a record size below 18 or a key id past 255 bytes. The
  bounds are the crypto package's `Coding` constants, as they are the
  crate's. A
  message key and a salt are drawn from the host unless a source of bytes
  is handed in, as a test does.

```php
use Lunarlight\Crypto\Subscription;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Secret\Secret;

$to = Subscription::fromBase64url($keys['p256dh'], Secret::named('PUSH_AUTH', $keys['auth']));
$body = Push::sealedPush($to, json_encode(['wake' => true]), padding: 32);
// POST $body to the endpoint with `Content-Encoding: aes128gcm`
```

The crypto package keeps what reads a key and names an algorithm; this one
is what signs and verifies with a key, as the Rust adapter is beside the
core crate. Its own runner asks it the Ed25519 cases of
`vectors/crypto/verify/`, the ECDSA cases of `sign/`, and every case of
`agree/`, `agreement-public/`, `push-seal/`, `push-open/`, `coded-seal/`,
`coded-open/` and `vapid/token/`, and refuses a case of any other kind.
An ECDSA signature is random, so it is checked by the key and not
compared.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
