# nightworksio/lunarlight-crypto

The keys a signature is made and checked with, read as the Rust crate
`lunarlight-crypto` reads them, and the algorithms by the names JWS and
HTTP Message Signatures give them. PHP 8.4 with
`nightworksio/lunarlight-secret`. `nightworksio/lunarlight-crypto-rustcrypto`
signs and verifies with Ed25519 with the keys it reads, as the Rust
adapter is beside the core crate.

```php
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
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

- `Algorithm` is every algorithm JWS, COSE and X.509 sign with, by the name
  the Rust crate gives it (`RsaPkcs1Sha256`, `Ed25519`, `MlDsa44`), with its
  JWS name where it has one (`jws`, `fromJws`), the name HTTP Message
  Signatures give it where their registry has one (`http`, `fromHttp`), its
  COSE number (`cose`, `fromCose`, which reads RFC 9864's numbers by curve
  too), the kind of key it takes (`KeyKind`), the hash it signs over, and
  whether it is made and not only checked (`signs`): RSA over SHA-1 and
  ML-DSA are checked and never made. `name` is the name it is shown by.
- `Jwk::read` and `Jwk::readSecret` read one JSON Web Key of type `RSA`,
  `EC` on P-256 or P-384, `OKP` on Ed25519, or `oct`, with its `kid`, `alg`
  and `use`. A member is base64url without padding, in the one spelling an
  encoder writes. A private RSA key is read with its primes, as every
  library signs with them, and one of more primes is refused.
- `JwkSet::read` reads the keys an issuer publishes, within `Limits`: 256
  KiB and 64 keys, or the bounds its `bytes` and `keys` set. A member it cannot read is passed over, as RFC
  7517 allows, so one key of a new kind does not stop the others from being
  found: `skipped` counts them and `skips` says whether one of them had an
  id. `find` looks a key up by its `kid` and `only` is the one key a set
  holds.
- `Compact::read` reads a JSON Web Signature in its compact form within 16
  KiB: three parts in base64url and a header that is a JSON object.
  `algorithm` is the header's `alg`, where the caller accepts it and
  nothing is marked critical; `key` is the key its `kid` names in a
  `JwkSet`, or the only one, where it fits the algorithm; and `verify`
  checks the signature through the callable it is handed. Each refusal is a
  `JwsError` of the kind the Rust crate names. `Jws` writes a token: its
  `signingInput`, the `compact` token, and one signed through a callable.
- `PublicKey` is read from a `SubjectPublicKeyInfo`, PKCS#1, either in PEM,
  or a JWK, and written back as each; an ML-DSA key (`mlDsa`) has no JWK.
  `PublicKey::fromCose` reads the `COSE_Key` bytes start with, in CTAP2's
  canonical CBOR, as a `CoseKey`: the key, the algorithm its required `alg`
  names, which fits it, and the bytes it took. Two keys are `equals` however
  each was written. `takes` says whether a signature is made or checked with it
  at all: an RSA key with an odd modulus of 2048 to 8192 bits and an odd
  exponent above 1 and at most 2^33 - 1, as every implementation takes one
  (`takesFrom` moves the floor).
- `PrivateKey` is read from PKCS#8, PKCS#1, SEC1 or PEM, or from a JWK, and
  held as PKCS#8 in a `Secret`, which `exposePkcs8` hands to what signs;
  `exposeEd25519Seed` hands it an Ed25519 key's seed alone. A key that
  cannot be read is refused when it is made. Printing, dumping and encoding
  it as JSON show its kind and the secret's name, never the key, and it
  cannot be serialised; `SharedKey`, the secret of an HMAC, is shown the
  same way. Each key uses `HoldsSecret` of `nightworksio/lunarlight-secret`,
  so every key is shown one way.
- `Der` reads DER one element at a time, in the one spelling DER gives each,
  with tag numbers of more than one byte; a tag is one integer, its class
  and form above 2^28 (`Der::tag`, `explicit`, `implicit`).
- `Curve::signatureFromDer` and `signatureToDer` turn an ECDSA signature
  between the DER that OpenSSL writes and the fixed length JWS writes.
- `AgreementPublicKey` and `AgreementPrivateKey` are the halves of an
  ECDH key pair on P-256, an uncompressed point and a scalar, read from
  their bytes or from base64url as Web Push hands out `p256dh`; `AuthSecret`
  is a subscription's `auth` and `Subscription` the two a sender is handed.
  The private halves are shown as `PrivateKey` is. `Coding` names the
  bounds of RFC 8188's coding and of a push message in it, as the crate's
  constants do: `SALT_LENGTH`, `FEWEST_RECORD_BYTES`, `PUSH_RECORD_SIZE`
  and `MOST_PUSH_BYTES`. Agreeing a secret and sealing a push message with
  them are `nightworksio/lunarlight-crypto-rustcrypto`'s.
- `VapidKey` is an application server's VAPID key (RFC 8292): a key on
  P-256 read from any form `PrivateKey` reads, with the public point it
  carries, or from the base64url pair a Web Push library hands out.
  `applicationServerKey` is the point a browser subscribes with. `Subject`
  is the `mailto:` or `https:` contact a token names, `Claims` the push
  service's origin, an expiry counted from the time the caller's clock
  gives, a second to a day later, and the contact. `Vapid::token` signs
  them with ES256 through a callable and `Vapid::authorization` writes the
  `vapid t=…, k=…` value; both are secrets. `VapidError` names each
  refusal: `curve`, `unpaired`, `subject`, `audience` or `lifetime`.
- `Parts` is one SHA-256 of a named domain tag and a list of parts, each
  written after its length as its `Framing` says, so that no two lists are
  the same bytes: `Netstring`, or the length as eight bytes `LittleEndian`
  or `BigEndian`. A digest that is kept cannot change, so the framing is
  the caller's to name; `Parts::untagged` is only for keeping digests
  taken before a tag was named. `Digest::of` is the SHA-256 of bytes as
  they are. `Digest` writes either as hex whole (`hex`) or half
  (`halfHex`), and `bucket` reads it as a number below a count with no
  modulo bias. `Bucket::of` is a subject's stable bucket in an
  experiment, and `Bucket::rollout` whether a percentage rollout reaches
  a subject, the same as the crate's for the same names.
- `KeyError` says why a key is refused, by the kind every language names
  it with: `armour`, `encoding`, `json`, `unsupported`, `invalid` or
  `too_large`. It names the secret, never the key. `CryptoError` says why
  what the adapter was asked was not done: `refused`, `unsealable`,
  `unsealed`, `too_long` or `uncodable`.

A secret's bytes leave a key only through a method whose name starts with
`expose`, so that every place they do is found by its name.

Every reader is bounded, as the crate's is: a key is read from at most
32 KiB of DER or 64 KiB of text, and an RSA modulus is at most 16384 bits.

The answers are those of `vectors/crypto/algorithm/`, `key/`, `ecdsa/`,
`jwk-set/`, `jws/`, `vapid/key/`, `vapid/subject/`, `parts/`, `digest/`,
`bucket/` and `rollout/`; the Ed25519 cases
of `verify/` and VAPID's tokens are the adapter's, which its own runner
asks. Signing and
checking with RSA, ECDSA and HMAC, sealing and the sealed box are the ports
of the crate, whose implementations are Rust's.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
