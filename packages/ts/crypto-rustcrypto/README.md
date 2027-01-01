# @nightworksio/lunarlight-crypto-rustcrypto

The ports of the Rust crate `lunarlight-crypto-rustcrypto` carried out with
WebCrypto, for the keys `@nightworksio/lunarlight-crypto` reads: signatures
made and checked as that crate makes and checks them, Ed25519 as strictly,
and keys agreed, values sealed and push messages sealed byte for byte as it
writes them.

It is the one place the TypeScript packages ask WebCrypto to sign or
verify. It depends on that package and on `@nightworksio/lunarlight-shared`,
and on nothing of Node's, so it runs in a Worker as it does in Node.

```ts
import { PrivateKey, PublicKey } from '@nightworksio/lunarlight-crypto';
import { publicOf, sign, verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret } from '@nightworksio/lunarlight-secret';

const key = PrivateKey.fromPem(Secret.named('SIGNING_KEY', pem));
const signature = await sign('EcdsaP256Sha256', key, message); // r and s, as JWS writes them

const published = PublicKey.fromPem(pem);
await verify('EcdsaP256Sha256', published, message, signature); // true
(await publicOf(key)).equals(published); // true
```

- `sign` and `verify` are the `Signer` and `Verifier` ports, for every
  algorithm the crate names: HMAC under a `SharedKey`, RSASSA-PKCS1-v1_5
  and RSASSA-PSS, ECDSA on P-256 and P-384 over SHA-256 or SHA-384 with `r`
  and `s` at the length of the curve, and Ed25519; RSA over SHA-1 and
  ML-DSA-44, -65 and -87 are checked and never made. ML-DSA is checked here
  rather than by WebCrypto, which in a Worker checks none, so that it is
  answered the same on every runtime: of the message with an empty context,
  as COSE and X.509 sign it, with SHAKE128 and SHAKE256 of its own. Each
  throws a `CryptoError` of the kind
  Rust names: `wrong_key` for a key of another kind than the algorithm takes,
  `unsupported` for one that is never made,
  and `refused` for an RSA key the crypto package's key does not take, a
  private key whose public half is not its own, or one WebCrypto does not
  import. A signature that does not hold is `false`, and so is one that is
  no signature at all. `verify` takes the fewest bits of an RSA key it
  checks with as its last argument, where a caller has promised to take
  what another verifier takes. `publicOf` is a private key's public half.
- `mac` and `macHolds` make and compare an HMAC over the bytes of a key,
  SHA-1 among its hashes, for the senders that still sign with it.
- `ed25519Verifies` refuses what a strict verifier refuses, before WebCrypto
  is asked: a key or a signature's point of small order, and a coordinate
  that is not reduced (the crypto package's `ed25519Weak`). RFC 8032 lets
  a verifier take them, and each lets one signature fit more than one
  message.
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

- `seal` and `open` are the `Sealer` port: a value sealed under a
  `SharedKey` for a purpose, bound to data, as the crate writes it, the
  16 bytes of a salt, the 12 bytes of a nonce, the ciphertext and the 16 bytes of the tag, under
  the key HKDF-SHA256 derives from the shared key with the salt for the
  purpose, and for
  ChaCha20-Poly1305 its name too, so one key never seals under two
  algorithms. The `Sealing` names the cipher: AES-256-GCM, by WebCrypto,
  where it names none, or ChaCha20-Poly1305 of RFC 8439, by code of its
  own, since WebCrypto does not carry it, for a host without AES in its
  instructions. A value opens with the cipher it was sealed with alone, as
  a `SecretBytes`; `open` throws a `CryptoError` of `unsealed` for a value
  sealed otherwise, changed or cut, and `seal` one of `unsealable` where no
  nonce is drawn.
- `openEarlier` opens a value kept in the earlier form, which has no salt.
  Nothing seals in it, and `open` opens none of it: ask for it by name once
  `open` refused a value, and `seal` what it held when you next write it. A
  build that reads the earlier form alone does not open what you sealed
  since.
- `sealUnder` and `openUnder` seal and open a value under a `SealingKey`,
  32 bytes of yours, bound to data, with a version as the first byte. The
  nonce is drawn here and is never yours to hand over.
- `bundled` writes an `x509.Certificate` and its private key in a PKCS#12
  bundle, as a server built on .NET or the JVM reads the two as one file,
  answered as a `SecretBytes` named as the key is. It is laid out as RFC
  7292 has it, under algorithms OpenSSL, .NET, the JVM and Windows each
  read: the certificate in an `encryptedData` and the key in a
  `pkcs8ShroudedKeyBag`, each under
  PBES2 with PBKDF2-HMAC-SHA256 and AES-256-CBC, both bags carrying the
  SHA-256 of the certificate as their `localKeyId` and the `name` given as
  their `friendlyName`, and the whole held to an HMAC-SHA256 under RFC
  7292's derivation of a key, its iterations left out at one, as
  `macData` takes one by default. The password may be empty; its keys take
  10,000 iterations unless `iterations` names 10,000
  (`FLOOR_PKCS12_ITERATIONS`) to 100,000, or from 1 where `belowFloor`
  asks for fewer than the floor, for a test or a reader that cannot be
  changed. It throws a `BundleError` of `iterations`, `below_floor`,
  `name` (empty, or past Unicode's first plane) or `unpaired`, or a `CryptoError` of `refused` or `unsealable`.
  Its salts and IVs are drawn from `crypto.getRandomValues` unless a source
  of bytes is handed in.
- `unbundled` reads a PKCS#12 bundle anybody wrote by its password, and
  answers its private key, a secret named as the bundle is, and its
  certificates, the key's own first. Its MAC is compared before anything in
  it is decrypted, and a bundle without one is refused. It is read from at
  most 256 KiB, with at most 64 bags nested at most 4 deep, and within
  1,000,000 iterations in all unless `iterations` says otherwise, those of
  each key and each IV that is derived counted.
  Cloudflare Workers derives no key of PBKDF2 past 100,000 iterations, and
  a bundle of more is refused there as `iterations`.
  Chromium's WebCrypto has no AES-192, so a bundle encrypted under it is
  read in Node and in a Worker, but refused in a Chromium browser.
- A bundle under SHA-1, triple DES or RC2, as older programs write one, is
  refused as `old_algorithm` unless `allowed` names each (`sha1`,
  `triple_des`, `rc2`). Web Crypto carries neither cipher, so the two are
  worked out here. `UnbundleError` has the kinds the Rust crate names.
- `drawn` draws a private key of a kind, so that a certificate made for a
  server needs no key from anywhere else: an Ed25519 key from 32 bytes, its
  seed, and a key on P-256 or P-384 from the curve's length of bytes, read
  big-endian and drawn again where they are zero or not below the curve's
  order, at most `MOST_SCALAR_DRAWS` (4) times, its point worked out by
  WebCrypto. Each is written as PKCS#8 as OpenSSL writes one, byte for byte
  as the crate draws it from the same bytes. It throws a `DrawError` of
  `unsupported` for any other kind, before anything is drawn,
  `unavailable` where no bytes are drawn, or `out_of_range` where no draw
  is a scalar. Its bytes are drawn from `crypto.getRandomValues` unless a
  source of bytes is handed in.

```ts
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { open, seal } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret } from '@nightworksio/lunarlight-secret';

const key = SharedKey.fromText(Secret.named('APP_KEY', appKey));
const sealing = { purpose: 'token', bound: recordId, cipher: 'ChaCha20-Poly1305' } as const;
const kept = await seal(key, sealing, token);
(await open(key, sealing, kept)).expose(); // token
```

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
core crate.

Its answers are every case of `vectors/crypto/sign/`, `verify/`, `seal/`,
`seal-under/`, `open/`, `open-earlier/`, `open-under/`, `agree/`, `agreement-public/`,
`push-seal/`, `push-open/`, `coded-seal/`, `coded-open/`, `vapid/token/`,
`x509/chain/`, `x509/make/`, `x509/issue/`, `x509/authority/`, `pkcs12/`,
`pkcs12-read/`, `drawn/` and `x5c/`, here and inside workerd.

The chains and tokens are checked and the certificates made by the crypto
package with `verify`, `sign` and `publicOf` from here; an ECDSA signature is
random, so it is checked by the key and not compared.

Its budget is 12,700 bytes, near 2,300 of them ML-DSA's check, near 1,100
ChaCha20-Poly1305's, near 1,400 a bundle written and near 3,400 one read.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
