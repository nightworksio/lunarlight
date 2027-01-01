# @nightworksio/lunarlight-crypto

The keys a signature is made and checked with, read as the Rust crate
`lunarlight-crypto` reads them, and the algorithms by the names JWS and
HTTP Message Signatures give them.

It depends on `@nightworksio/lunarlight-shared`,
`@nightworksio/lunarlight-calendar`, `@nightworksio/lunarlight-cbor` and
`@nightworksio/lunarlight-secret`, and on nothing of Node's, so it runs in a
Worker as it does in Node. `@nightworksio/lunarlight-crypto-rustcrypto`
signs and verifies with the keys it reads, as the Rust adapter is beside the
core crate.

```ts
import {
    Jwk,
    PrivateKey,
    PublicKey,
    fromHttp,
    fromJws,
    keyOf,
} from '@nightworksio/lunarlight-crypto';
import { ed25519Signed, ed25519Verifies } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret } from '@nightworksio/lunarlight-secret';

const jwk = Jwk.readSecret(Secret.named('SIGNING_JWK', json));
jwk.kind(); // 'ed25519'
jwk.fits('Ed25519'); // true: its kind, its `alg` and its `use` allow it
jwk.signing(); // its PrivateKey, held as PKCS#8

const key = PrivateKey.fromPem(Secret.named('WEBHOOK_KEY', pem)); // refused here where it is none
const signature = await ed25519Signed(key, message); // undefined where it is no Ed25519 key

const published = PublicKey.fromPem(pem);
published.toJwk(); // the text RFC 7638 hashes for its thumbprint
if (signature !== undefined) {
    await ed25519Verifies(published, message, signature);
}

fromJws('EdDSA'); // 'Ed25519'
keyOf(fromHttp('rsa-pss-sha512') ?? 'RsaPssSha512'); // 'rsa'
```

- `Algorithm` is every algorithm JWS, COSE and X.509 sign with, by the name
  the Rust crate gives it (`'RsaPkcs1Sha256'`, `'Ed25519'`, `'MlDsa44'`), in
  `ALGORITHMS`. `jwsNameOf` and `fromJws` give its JWS name where it has
  one, `httpNameOf` and `fromHttp` the name HTTP Message Signatures give it
  where their registry has one, `coseOf` and `fromCose` its COSE number,
  `keyOf` the kind of key it takes (`KeyKind`), `hashOf` the hash it signs
  over, `nameOf` the name it is shown by, and `signs` whether it is made and
  not only checked: RSA over SHA-1 and ML-DSA are checked and never made.
- `Jwk.read` and `Jwk.readSecret` read one JSON Web Key of type `RSA`, `EC`
  on P-256 or P-384, `OKP` on Ed25519, or `oct`, with its `kid`, `alg` and
  `use`. A member is base64url without padding, in the one spelling an
  encoder writes, and the JSON is read as the Rust crate reads it: half a
  character, a number past the largest and a value nested deeper than 127
  are refused. A private RSA key is read with its primes, as every library
  signs with them, and one of more primes is refused.
- `JwkSet.read` reads the keys an issuer publishes, within `Limits`: 256
  KiB and 64 keys, or the bounds its `bytes` and `keys` set. A member it cannot read is passed
  over, as RFC 7517 allows, so one key of a new kind does not stop the
  others from being found: `skipped` counts them and `skips` says whether
  one of them had an id. `find` looks a key up by its `kid` and `only` is
  the one key a set holds.
- `Jwk.publicOf` makes a public key a JWK to publish, and `withId`,
  `withAlgorithm` and `withUsage` give it its `kid`, `alg` and `use`.
  `JwkSet.of` and `with` make a set, and `toJson` writes it as an issuer
  publishes it: each key's public members with its `kid`, `alg` and
  `use`, in the order of their names, as the crate writes it, and never a
  private member or a shared key (`Jwk.toPublicJson` is one key's).
- `Compact.read` reads a JSON Web Signature in its compact form within 16
  KiB: three parts in base64url and a header that is a JSON object.
  `algorithm` is the header's `alg`, where the caller accepts it and
  nothing is marked critical; `key` is the key its `kid` names in a
  `JwkSet`, or the only one, where it fits the algorithm; and `verify`
  checks the signature through the `verify` of
  `@nightworksio/lunarlight-crypto-rustcrypto`, or any function of its
  shape. Each refusal is a `JwsError` of the kind the Rust crate names.
  `signingInput`, `compact` and `sign` write a token. A token that carries
  its key's certificates in `x5c` is checked by `verifyChained`, by the
  first of them, once an `x509.Check` finds the chain vouches for its key;
  `certificates` reads them alone.
- `x509.Certificate.read` reads one X.509 certificate within 16 KiB: version
  1 or 3, its serial number, its issuer and subject as `Name`s, its dates in
  seconds since the Unix epoch, its key as a `PublicKey`, and its
  extensions, with the basic constraints, the key usage and the extended
  key usage read as they are read. It reads leniently unless it is given
  `'strict'`: a negative serial number (`serial` is its magnitude, and
  `negativeSerial` says so) and ECDSA named with a `NULL` parameter, both
  of which real authenticators write, are read, and a strict reading
  refuses them as `negative_serial` and `null_parameters`. `x509.Check`
  checks a chain, the key's
  own certificate first, to the roots the caller gives at the `Date` its
  clock gives, through the `verify` of
  `@nightworksio/lunarlight-crypto-rustcrypto`, and is refused by the first
  rule it breaks, a `ChainError` of the kind the Rust crate names: RSA over
  SHA-1 only where `accepting` names it, the key's own dates set aside
  only where `ignoringTheKeysDates` says so, and the root's, which it is
  held to as `root_out_of_date`, only where `ignoringTheRootsDates` does.
  A certificate signed under RSASSA-PSS is read, and signs nothing a chain
  is checked with.
- `alternativeNames` of a certificate reads the names it is made out to
  beside its subject, each by its `kind`: `email`, `dns`, `uri`, `address`,
  `directory`, `registered`, `other`, `x400` or `edi_party`. One that is not
  written as its kind is refuses them all as `unreadable_name`.
- `nameConstraints` reads what names an authority lets the certificates
  below it bear, an `x509.NameConstraints`. A chain is held to those of
  every authority in it and of its root: a name outside them is refused as
  `outside_constraints`, and one that cannot be compared as
  `uncompared_name`.
- `x509.RevocationList.read` reads a certificate revocation list within
  1 MiB, or refuses it as `unreadable_list`. `Check.against` holds each
  certificate of a chain to its issuer's list: one a list names is
  `revoked`, and one no list answers for is `revocation_unknown`.
  `revocationPoints` of a certificate says where its issuer publishes one,
  for the caller to fetch.
- `x509.Authority.of` is an authority the caller holds, its certificate and
  its key, and `issue` the certificate an `x509.SelfSigned` asks for, signed
  by that key for another's public key. A name outside the authority's
  constraints is refused before anything is signed.
- `x509.SelfSignedAuthority` makes the certificate of an authority of your
  own. `permitting` names the hosts and the networks (`x509.Network`) it may
  vouch for, and excludes whole each kind it is given none of; `ofAnyName`
  is asked for where it may vouch for any; no authority stands below it
  unless `withPathLength` says so; and `forPurposes` names an extended key
  usage, which it has none of by itself.
- `x509.SelfSigned` makes a certificate signed by its own key, for the
  names (`x509.Named.dns`) and the addresses (`x509.Named.address`) a
  server is reached by, for a party that pins it rather than trusting a
  root: `withCommonName`, `holding`, `forPurposes` and `signedUnder` change
  what is written, and `sign` signs it through the `sign` and `publicOf` of
  `@nightworksio/lunarlight-crypto-rustcrypto`. It writes the bytes the
  Rust crate writes for the same key, names and dates, and refuses with a
  `MadeError` of the kind the crate names.
- `PublicKey` is read from a `SubjectPublicKeyInfo`, PKCS#1, either in PEM,
  or a JWK, and written back as each; an ML-DSA key (`mlDsa`) has no JWK.
  `PublicKey.fromCose` reads the `COSE_Key` bytes start with, in CTAP2's
  canonical CBOR, as a `CoseKey`: the key, the algorithm its required `alg`
  names, which fits it, and the bytes it took. Two keys are `equals` however
  each was written. `takes` says whether a signature is made or checked with it
  at all: an RSA key with an odd modulus of 2048 to 8192 bits and an odd
  exponent above 1 and at most 2^33 - 1, as every implementation takes one
  (`takesFrom` moves the floor).
- `PrivateKey` is read from PKCS#8, PKCS#1 or SEC1, each handed over as a
  `SecretBytes`, from PEM, or from a JWK, and held as PKCS#8;
  `exposePkcs8` hands out a copy, and `Ed25519Pkcs8` reads an Ed25519
  key's seed and the public key it carries out of it, as the crate's reader
  does, for an implementation that imports the seed alone after
  `ED25519_PKCS8_PREFIX`. A key that cannot be read is refused when it is
  made. `String`, `JSON.stringify` and Node's `inspect` show the secret's
  name and never the key; `SharedKey`, the secret of an HMAC, made of a
  `SecretBytes` or of a `Secret`'s text, is shown the same way. Each key is
  a `HoldsSecret` of `@nightworksio/lunarlight-secret`, so every key is
  shown one way.
- `der` reads DER one element at a time, in the one spelling DER gives each,
  with tag numbers of more than one byte; a tag is one number, its class and
  form above 2^28 (`der.tag`, `der.explicit`, `der.implicit`, and
  `der.tagFromByte`, which makes one from the one byte it is written in).
- `pem` writes and reads RFC 7468's armour for anything public, and refuses
  a private key's block; `pem.armourPrivate` writes a PKCS#8 key's
  `PRIVATE KEY` block, of a key of any kind, from a `SecretBytes` into a
  `Secret` named as it is.
- `signatureFromDer` and `signatureToDer` turn an ECDSA signature between
  DER and the fixed length JWS and WebCrypto write.
- `AgreementPublicKey` and `AgreementPrivateKey` are the halves of an ECDH
  key pair on P-256, an uncompressed point and a scalar, read from their
  bytes, a `SecretBytes` for the scalar, or from base64url as Web Push
  hands out `p256dh`; `AuthSecret` is a
  subscription's `auth` and `Subscription` the two a sender is handed. The
  private halves are shown as `PrivateKey` is. `SALT_LENGTH`,
  `FEWEST_RECORD_BYTES`, `PUSH_RECORD_SIZE` and `MOST_PUSH_BYTES` are the
  bounds of RFC 8188's coding and of a push message in it, as the crate
  names them. `readCoded` reads a coded body's header as a `Coded`: its
  salt, its `Coding` (the record size and the key id) and its records, or
  nothing where the header is cut short or names a record size below 18,
  so that every implementation of the ports reads it alike. Agreeing a
  secret and sealing a push message with them are
  `@nightworksio/lunarlight-crypto-rustcrypto`'s.
- `VapidKey` is an application server's VAPID key (RFC 8292): a key on
  P-256 read from any form `PrivateKey` reads, with the public point it
  carries, or from the base64url pair a Web Push library hands out.
  `applicationServerKey` is the point a browser subscribes with. `Subject`
  is the `mailto:` or `https:` contact a token names, `Claims` the push
  service's origin, an expiry counted from the `Date` the caller's clock
  gives, a second to a day later, and the contact. `vapidToken` signs them
  with ES256 through the `sign` of
  `@nightworksio/lunarlight-crypto-rustcrypto`, or any function of its
  shape, and `vapidAuthorization` writes the `vapid t=…, k=…` value; both
  are secrets. `VapidError` names each refusal: `curve`, `unpaired`,
  `subject`, `audience` or `lifetime`.
- `Parts` is one SHA-256 of a named domain tag and a list of parts, each
  written after its length as its `Framing` says, so that no two lists are
  the same bytes: `'netstring'`, or the length as eight bytes
  `'little_endian'` or `'big_endian'`. A digest that is kept cannot change,
  so the framing is the caller's to name; `Parts.untagged` is only for
  keeping digests taken before a tag was named. `Digest.of` is the SHA-256
  of bytes as they are. `Digest` writes either as hex whole (`hex`) or
  half (`halfHex`), and `bucket` reads it as a number below a count with
  no modulo bias. `bucket` is a subject's stable bucket in an
  experiment, and `rollout` whether a percentage rollout reaches a
  subject, the same as the crate's for the same names.
- `digestBy` is the digest of bytes by a `DigestHash`, `'SHA-1'`,
  `'SHA-256'`, `'SHA-384'` or `'SHA-512'` (`DIGEST_HASHES`), the hash a
  format names a digest of its own by, mapped onto these.
- `base64` and `fromBase64` write and read standard base64 with its
  padding, and `hex` and `fromHex` hexadecimal, written in lower case and
  read in either, beside `base64url` and `fromBase64url`. Each reader
  refuses what an encoder would not have written, a missing pad, a space,
  another alphabet, a bit set past the last byte or an odd digit, and
  answers `undefined`, so a value has one spelling. `fromBase64Into` and
  `fromBase64urlInto` read as strictly into a `Uint8Array` the caller
  holds, and answer how many bytes they wrote, or `undefined` where the
  text is refused or its bytes do not fit.
- `ed25519Weak` names the Ed25519 points a strict verifier refuses, those
  of small order and those whose coordinate is not reduced, which every
  implementation of the ports refuses before it is asked.
- `Sealing` is what a value is sealed for, its purpose and the data it is
  bound to, and the `Cipher` it is sealed with: `'AES-256-GCM'`, where it
  names none, or `'ChaCha20-Poly1305'` (`CIPHERS`, `cipherNamed`).
  `sealingInfo` is the info HKDF-SHA256 derives the key with: the purpose,
  and for ChaCha20-Poly1305 a zero byte and the cipher's name, so one key
  never seals under two algorithms. The adapter package seals and opens
  the value.
- `SealingKey` is a 32-byte key of yours that values are sealed under with
  associated data, in a form whose first byte is its version. The adapter
  package seals and opens the value. One key seals as many values as there
  are, as each is sealed under a key of its own.
- `password.PasswordHash` is a password's hash as other programs write and
  read it: Argon2id in the PHC string format, bcrypt in its modular crypt
  form (`$2b$`, and `$2a$` and `$2y$` read and written back as they were),
  and PBKDF2-SHA512 in a Qt program's `@ByteArray(salt:hash)`. `read` holds
  a hash to a `password.Limits`, the Rust crate's bounds where it is given
  none, and reads a Qt hash at the iterations given it,
  `password.QT_ITERATIONS` where none are; `make` hashes a
  `Secret` with a salt drawn from the host, `salted` with the one given,
  and `verifies` checks a password, comparing in constant time; `written`
  is the hash in its form, a `Secret`. `password.ARGON2ID` (OWASP's 19 MiB,
  two passes, one lane), `password.BCRYPT` (cost 10) and
  `password.QT_PBKDF2_SHA512` (100,000 iterations) are the defaults. A
  hash is made at no less than the floor, OWASP's least:
  `password.FLOOR_ARGON2_WORK` (35,840 KiB times passes, such as 7 MiB and
  five passes), `password.FLOOR_BCRYPT_COST` (10) and
  `password.FLOOR_QT_ITERATIONS` (10,000). `password.belowFloor(hashing)`
  makes one below it, for a test or to match a system that checks cheaper
  hashes; a hash that is read is not held to the floor, and
  `password.meetsFloor` tells a caller to make it again. bcrypt makes no
  hash of a password past 72 bytes or holding a NUL. A
  `password.PasswordError` names each refusal: `malformed`, `unsupported`,
  `too_costly`, `invalid`, `below_floor`, `too_long`, `nul_byte` or
  `unsalted`. PBKDF2 is
  Web Crypto's; Argon2id and bcrypt, which no platform carries, are worked
  out here, Blowfish's tables from π when bcrypt is first asked for. A host
  may hold PBKDF2 to fewer iterations than a Qt hash names, as Cloudflare
  Workers does above a cap of its own; what Web Crypto throws is then a
  `too_costly` refusal, with the host's error as its cause.
- `KeyError` says why a key is refused, by the kind every language names it
  with: `armour`, `encoding`, `json`, `unsupported`, `invalid` or
  `too_large`. It names the secret, never the key. `CryptoError` says why
  what the adapter was asked was not done: `wrong_key`, `refused`,
  `unsupported`, `unsealable`, `unsealed`, `too_long` or `uncodable`.

A secret's bytes leave a key only through a method whose name starts with
`expose`, so that every place they do is found by its name.

Every reader is bounded, as the crate's is: a key is read from at most
32 KiB of DER or 64 KiB of text, and an RSA modulus is at most 16384 bits;
a certificate from at most 16 KiB with 64 extensions, and a chain of at
most ten.

The answers are those of `vectors/crypto/algorithm/`, `key/`, `ecdsa/`,
`jwk-set/`, `jws/`, `x509/read/`, `x509/list/`, `x509/points/`, `x509/names/`, `vapid/key/`, `vapid/subject/`, `parts/`,
`digest/`, `bucket/`, `rollout/`, `base64/`, `base64url/`, `hex/`,
`jwk-write/` and `password/`.

Those of `sign/`, `verify/`, `seal/`, `open/`, `x509/chain/`, `x509/make/`,
`x509/issue/`, `x509/authority/`, `pkcs12/`, `pkcs12-read/`, `x5c/` and `vapid/token/` are the
adapter's. The sealed box is a
port of the crate whose implementations are Rust's.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
