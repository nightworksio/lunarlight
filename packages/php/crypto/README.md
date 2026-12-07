# nightworksio/lunarlight-crypto

The keys a signature is made and checked with, read as the Rust crate
`lunarlight-crypto` reads them, and the algorithms by the names JWS and
HTTP Message Signatures give them. PHP 8.4 with `nightworksio/lunarlight-secret`;
ext-sodium to sign and verify with Ed25519.

```php
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Ed25519;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Secret\Secret;

$jwk = Jwk::readSecret(Secret::named('SIGNING_JWK', $json));
$jwk->kind();                     // KeyKind::Ed25519
$jwk->fits(Algorithm::Ed25519);   // true: its kind, its `alg` and its `use` allow it
$jwk->signing();                  // its PrivateKey, held as PKCS#8 in a Secret

$key = PrivateKey::fromPem(Secret::named('WEBHOOK_KEY', $pem)); // refused here where it is none
$signature = Ed25519::signed($key, $message);

$public = PublicKey::fromPem($published);
$public->toJwk();                 // the text RFC 7638 hashes for its thumbprint
Ed25519::verifies($public, $message, $signature);

Algorithm::fromJws('EdDSA');      // Algorithm::Ed25519
Algorithm::fromHttp('rsa-pss-sha512')?->key(); // KeyKind::Rsa
```

- `Algorithm` is every algorithm JWS signs with, by the name the Rust crate
  gives it (`RsaPkcs1Sha256`, `Ed25519`), with its JWS name (`jws`,
  `fromJws`), the name HTTP Message Signatures give it where their registry
  has one (`http`, `fromHttp`), the kind of key it takes (`KeyKind`) and the
  hash it signs over.
- `Jwk::read` and `Jwk::readSecret` read one JSON Web Key of type `RSA`,
  `EC` on P-256 or P-384, `OKP` on Ed25519, or `oct`, with its `kid`, `alg`
  and `use`. A member is base64url without padding, in the one spelling an
  encoder writes. A private RSA key is read with its primes, as every
  library signs with them, and one of more primes is refused.
- `PublicKey` is read from a `SubjectPublicKeyInfo`, PKCS#1, either in PEM,
  or a JWK, and written back as each. Two keys are `equals` however each
  was written. `takes` says whether a signature is made or checked with it
  at all: an RSA key with an odd modulus of 2048 to 8192 bits and an odd
  exponent above 1 and at most 2^33 - 1, as every implementation takes one
  (`takesFrom` moves the floor).
- `PrivateKey` is read from PKCS#8, PKCS#1, SEC1 or PEM, or from a JWK, and
  held as PKCS#8 in a `Secret`, which `exposePkcs8` hands to what signs;
  `exposeEd25519Seed` hands it an Ed25519 key's seed alone. A key that
  cannot be read is refused when it is made. Printing, dumping and encoding
  it as JSON show its kind and the secret's name, never the key, and it
  cannot be serialised; `SharedKey`, the secret of an HMAC, is shown the
  same way.
- `Curve::signatureFromDer` and `signatureToDer` turn an ECDSA signature
  between the DER that OpenSSL writes and the fixed length JWS writes.
- `Ed25519::verifies` refuses what a strict verifier refuses, before sodium
  is asked: a key or a signature's point of small order, and a coordinate
  that is not reduced. `Ed25519::signed` signs with a private key's seed.
- `KeyError` says why a key is refused, by the kind every language names
  it with: `armour`, `encoding`, `json`, `unsupported`, `invalid` or
  `too_large`. It names the secret, never the key.

A secret's bytes leave a key only through a method whose name starts with
`expose`, so that every place they do is found by its name.

Every reader is bounded, as the crate's is: a key is read from at most
32 KiB of DER or 64 KiB of text, and an RSA modulus is at most 16384 bits.

The answers are those of `vectors/crypto/algorithm/`, `key/`, `ecdsa/` and
the Ed25519 cases of `verify/`. Signing and checking with RSA, ECDSA and
HMAC, sealing and the sealed box are the ports of the crate, whose
implementations are Rust's.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
