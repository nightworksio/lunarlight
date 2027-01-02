# lunarlight-crypto-rustcrypto

The ports of `lunarlight-crypto` carried out in pure Rust, with the
`RustCrypto` libraries.

`RustCrypto` signs, verifies, seals and agrees secrets. Nothing in it
is C or assembly that a target has to have a compiler for, so it builds
wherever a core crate does, `wasm32-unknown-unknown` and `wasm32-wasip2`
among them.

It has no source of random bytes of its own: a nonce, a salt and the
blinding of an RSA signature are drawn from the
`Random` it is made with, so a Worker hands it
the host's and a test hands it bytes it chose. Checking a signature draws
nothing, and `RustCrypto::verifying` is made with no source at all.

Made with a source, it is that source too: a
`Random` whose every draw is the source's, so
a caller that signs and draws beside it, an identifier or a key, hands
one value to both.

Every future it answers with is ready at once, so each port has a plain
method beside it, for the caller that is not asynchronous:

- `RustCrypto::signed`, `RustCrypto::public_half` and
  `RustCrypto::verified`;
- `RustCrypto::sealed`, `RustCrypto::opened` and
  `RustCrypto::opened_earlier`;
- `RustCrypto::sealed_box`, `RustCrypto::opened_box` and
  `RustCrypto::box_public_half`;
- `RustCrypto::agreed` and `RustCrypto::agreement_public_half`;
- `RustCrypto::sealed_push` and `RustCrypto::opened_push`;
- `RustCrypto::sealed_coded` and `RustCrypto::opened_coded`.

Beside the ports it writes a certificate and its private key in a
PKCS#12 bundle (`RustCrypto::bundled`), as a server that takes the two
as one file reads it: encrypted under PBES2, with AES-256-CBC under
keys PBKDF2-HMAC-SHA256 derives from a password that may be empty, and
held to an HMAC-SHA256, its salts and IVs drawn from the same
`Random`.

Its keys are derived with at least `FLOOR_PKCS12_ITERATIONS`
iterations unless the caller asks for fewer by name with
`Bundling::below_floor`.

It reads a bundle anybody wrote too (`RustCrypto::unbundled`), by its
password and within bounds: its MAC is compared in constant time before
anything is decrypted, and what is written under SHA-1, triple DES or
RC2 is read only where the caller names each (`OldAlgorithm`).

It draws a private key from that source too (`RustCrypto::drawn`), so
that a certificate made for a server
(`SelfSigned`) needs no key from
anywhere else:

- an Ed25519 key from 32 bytes, its seed;
- a key on P-256 or P-384 from the curve's length of bytes, read
  big-endian and drawn again where they are zero or not below the
  curve's order, at most `MOST_SCALAR_DRAWS` times.

Each is written as PKCS#8 as OpenSSL writes one, so that bytes a test
chose make the same key in every language. An RSA key is drawn by its
size (`RustCrypto::drawn_rsa`), one of `RSA_DRAWN_BITS`, its primes
searched for from the same source.

Its RSA is the `rsa` crate's, which carries the Marvin timing advisory
(RUSTSEC-2023-0071) and answers it from 0.10 on; a native process signs
and draws RSA with `lunarlight-crypto-native` where it can.

## What it takes, and what it refuses

- RSA keys from `lunarlight-crypto`'s
  `FEWEST_RSA_BITS` to
  `MOST_RSA_BITS` bits, with an odd
  modulus and an odd public exponent from 3 to 2^33 - 1. A key outside
  that is `CryptoError::Refused`
  rather than a signature that does not hold. The floor is the caller's
  to move, with `RustCrypto::taking_rsa_from`, and
  `RustCrypto::takes` says which of the two a key is before there is a
  signature.
- An ECDSA signature is made as RFC 6979 makes it, from the key and the
  message alone, so the same two give the same signature. Either curve
  signs over SHA-256 or SHA-384, the hash cut to the curve's bits where
  it is longer, and its nonce derived with that hash.
- RSA over SHA-1 and ML-DSA are checked and never made: signing with
  either is `CryptoError::Unsupported`.
  An ML-DSA signature is checked with an empty context, as COSE and
  X.509 make one; one of another length, or whose parts are out of
  their bounds, signed nothing.
- Ed25519 is checked strictly. A key or a signature's point of small
  order, a key that is not written in the one canonical way, and a
  signature whose point or scalar is not, are all a signature that does
  not hold: each of them lets one signature fit more than one message or
  one message have more than one signature.
- A sealed box is written byte for byte as libsodium writes one, and a
  recipient's key that is a point of small order is
  `CryptoError::Refused`, as
  libsodium refuses it.
- A key agreement on P-256 takes a public point only where it is on the
  curve, and a private scalar only where it is not zero and is below the
  curve's order; either otherwise is
  `CryptoError::Refused`. A
  push message's own key is drawn as 32 bytes, read big-endian, and
  drawn again where they are not such a scalar.
- A private key is read from its PKCS#8 by the library that signs with
  it. One that carries a public key that is not its own is refused, and
  so is one whose version says it carries a public key and does not.

## Features

Each family of algorithms is a feature, all on by default but one:
`rsa`, `ecdsa`, `ed25519`, `ml-dsa`, `seal` for sealing, `sealed-box`
for libsodium's sealed box, `ecdh` for the key agreement, `push` for
the content coding and Web Push, and `pkcs12` for the bundles, each of
the last four a build without it does not carry out at all.

A build that turns one off leaves its arithmetic out, and answers its
algorithms as
`CryptoError::Unsupported`,
and the public half of a key of its kind as
`CryptoError::UnsupportedKey`.

`chacha20-poly1305`, which `seal` turns on, carries
`RustCrypto::sealed` and `RustCrypto::opened` with that cipher
alone, for a build that has AES-256-GCM elsewhere. Without `seal` they
seal nothing with AES-256-GCM and open nothing sealed with it, and the
`Sealer` port, which carries both, is not
carried out.

HMAC, which `lunarlight-crypto` computes, is always there. `sha1`,
which checks RSA over SHA-1, is off unless a build opts in: SHA-1's
collisions are within reach, and what still needs it is a TPM's
attestation.

`problem`, off by default too, has each error explain itself as a
`lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
