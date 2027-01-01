/**
 * The Rust crate `lunarlight-crypto-rustcrypto`'s ports carried out with WebCrypto, for the keys
 * `@nightworksio/lunarlight-crypto` reads: signatures made and checked as that crate makes and
 * checks them, Ed25519 as strictly, and keys agreed, values sealed and push messages sealed byte
 * for byte as it writes them. It is the one place the packages ask WebCrypto to sign or verify.
 *
 * - {@link sign} and {@link verify} are the `Signer` and `Verifier` ports: every algorithm the
 *   crate names, refused as `wrong_key`, `refused` or `unsupported` as the crate refuses it, with a
 *   `CryptoError`. {@link publicOf} is a private key's public half, and {@link mac} and
 *   {@link macHolds} an HMAC over the bytes of a key, SHA-1 among its hashes; {@link hmac} and
 *   {@link hmacHolds} the same under a `SharedKey`, as the crate computes one in place.
 * - ML-DSA is checked here rather than by WebCrypto, which in a Worker checks none, with SHAKE of
 *   its own, so that every runtime gives the same answer.
 * - {@link ed25519Verifies} refuses what a strict verifier refuses before WebCrypto is asked, the
 *   points `@nightworksio/lunarlight-crypto`'s `ed25519Weak` names.
 * - {@link ed25519Signed} signs with the seed a private key exposes.
 * - {@link agreed} and {@link agreementPublic} are ECDH on P-256, and {@link sealPush} and
 *   {@link openPush} seal and open a Web Push message as RFC 8291 has it, in RFC 8188's
 *   `aes128gcm` coding, which {@link sealCoded} and {@link openCoded} are alone.
 * - {@link seal} and {@link open} are the `Sealer` port: a value sealed with AES-256-GCM by
 *   WebCrypto, or with ChaCha20-Poly1305 of RFC 8439 by code of its own, which WebCrypto does not
 *   carry, under the key HKDF-SHA256 derives for the purpose and the cipher, byte for byte as the
 *   crate seals it. {@link openEarlier} reads, by name alone, a value kept in the earlier form.
 * - {@link bundled} writes a certificate and its private key in a PKCS#12 bundle, as a server
 *   that takes the two as one file reads it: encrypted under PBES2, with AES-256-CBC under keys
 *   PBKDF2-HMAC-SHA256 derives from a password that may be empty, and held to an HMAC-SHA256, byte
 *   for byte as the crate writes it from the same drawn bytes.
 * - {@link unbundled} reads a bundle anybody wrote by its password, as the crate reads it: its MAC
 *   compared before anything is decrypted, within bounds on its bytes, its bags and its iterations,
 *   and under SHA-1, triple DES or RC2, whose arithmetic is this package's own, only where its
 *   caller names each.
 * - {@link drawn} draws a private key from a source of random bytes, so that a certificate made for
 *   a server needs no key from anywhere else: an Ed25519 key from 32 bytes, its seed, and a key on
 *   P-256 or P-384 from the curve's length of bytes, read big-endian and drawn again where they are
 *   zero or not below the curve's order, at most {@link MOST_SCALAR_DRAWS} times, each written as
 *   PKCS#8 byte for byte as the crate writes it from the same drawn bytes. {@link drawnRsa} draws
 *   an RSA key of one of {@link RSA_DRAWN_BITS} bits with WebCrypto, which searches for its primes
 *   with the host's source, so such a key is the same as the crate's in its shape alone.
 */

export { agreed, agreementPublic } from './agreement.ts';
export {
    DrawError,
    type DrawReason,
    MOST_SCALAR_DRAWS,
    RSA_DRAWN_BITS,
    RSA_DRAWN_EXPONENT,
    drawn,
    drawnRsa,
} from './drawing.ts';
export { ed25519Signed, ed25519Verifies } from './ed25519.ts';
export { openCoded, openPush, sealCoded, sealPush } from './push.ts';
export type { Random } from '@nightworksio/lunarlight-shared';
export {
    BundleError,
    type BundleReason,
    type Bundling,
    FLOOR_PKCS12_ITERATIONS,
    MOST_PKCS12_ITERATIONS,
    PKCS12_ITERATIONS,
    PKCS12_SALT_LENGTH,
    bundled,
} from './pkcs12.ts';
export {
    MOST_PKCS12_BAGS,
    MOST_PKCS12_BYTES,
    MOST_PKCS12_DEPTH,
    MOST_PKCS12_READ_ITERATIONS,
    type OldAlgorithm,
    UnbundleError,
    type UnbundleReason,
    type Unbundled,
    type Unbundling,
    unbundled,
} from './pkcs12/read.ts';
export { open, openEarlier, openUnder, seal, sealUnder } from './sealing.ts';
export { type MacHash, hmac, hmacHolds, mac, macHolds, publicOf, sign, verify } from './signing.ts';
