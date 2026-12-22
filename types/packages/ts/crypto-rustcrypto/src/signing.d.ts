import { type Bytes } from '../../bytes/src/index.ts';
import { type Algorithm, type DigestHash, type Hash, type PrivateKey, PublicKey, SharedKey } from '../../crypto/src/index.ts';
/** A hash an HMAC is made over: SHA-1 beside the ports' three, for the senders that still sign with it. */
export type MacHash = Hash | 'SHA-1';
/**
 * The HMAC of `message` under the bytes `key`, over `hash`. It is what the ports sign an HMAC with,
 * and SHA-1 besides, which nothing new is signed with and the ports do not name.
 */
export declare function mac(hash: MacHash, key: Bytes, message: Bytes): Promise<Bytes>;
/**
 * Whether `signature` is the HMAC of `message` under the bytes `key` over `hash`, compared by
 * WebCrypto in time that says nothing of where the two differ.
 */
export declare function macHolds(hash: MacHash, key: Bytes, message: Bytes, signature: Bytes): Promise<boolean>;
/**
 * The HMAC of `message` under `key`, over `hash`, as the Rust crate's `lunarlight_crypto::hmac`
 * computes it in place: as many bytes as the hash's digest. The name is held to
 * `digestHashNamed` first, so a name in another case, or one of WebCrypto's own, is refused with a
 * `TypeError`, as the crate holds none but its own. WebCrypto answers no HMAC at once, so the
 * answer is a promise here where the crate's is not.
 */
export declare function hmac(key: SharedKey, hash: DigestHash, message: Bytes): Promise<Bytes>;
/**
 * Whether `tag` is the HMAC of `message` under `key` over `hash`, compared by WebCrypto in time
 * that says nothing of where the two differ, as the Rust crate's `lunarlight_crypto::hmac_holds`
 * compares it. A tag of another length is not the HMAC.
 */
export declare function hmacHolds(key: SharedKey, hash: DigestHash, message: Bytes, tag: Bytes): Promise<boolean>;
/**
 * The signature of `message` by `key` under `algorithm`, as the `Signer` port makes it: an ECDSA
 * signature is `r` and `s` at the full length of the curve, and an RSA-PSS one is salted with as
 * many bytes as its hash has.
 *
 * It throws a `CryptoError` of `wrong_key` where the key is not of the kind the algorithm takes,
 * of `unsupported` for an algorithm that is checked and never made (RSA over SHA-1, ML-DSA), and of
 * `refused` where the key is refused: an RSA key the crypto package's key does not take, a private
 * key whose public half is not its own, or one WebCrypto does not import.
 */
export declare function sign(algorithm: Algorithm, key: SharedKey | PrivateKey, message: Bytes): Promise<Bytes>;
/**
 * Whether `signature` is `key`'s signature of `message` under `algorithm`, as the `Verifier` port
 * checks it. A signature that does not hold is `false`, and so is one that cannot be read as a
 * signature at all, and one by a point that is not on its curve.
 *
 * It throws a `CryptoError` of `wrong_key` where the key is not of the kind the algorithm takes,
 * and of `refused` for an RSA key that is not taken from `fewestRsaBits` up, as the crypto
 * package's key says: a caller that has promised to take what another verifier takes moves the
 * floor, as the Rust crate's `taking_rsa_from` does. ECDSA over the other curve's hash and RSA over
 * SHA-1 are checked as WebCrypto checks them, and ML-DSA here, with an empty context, as WebCrypto
 * in a Worker checks none.
 */
export declare function verify(algorithm: Algorithm, key: SharedKey | PublicKey, message: Bytes, signature: Bytes, fewestRsaBits?: number): Promise<boolean>;
/**
 * The public half of `key`, as the `Signer` port works it out: what is published so that others
 * can check what it signs. It throws a `CryptoError` of `unsupported_key`, naming the kind, where
 * the runtime's WebCrypto carries no key of the kind, as one without Ed25519 throws
 * `NotSupportedError`; and of `refused` where WebCrypto refuses the key itself, and for an RSA key
 * the crypto package's key does not take.
 */
export declare function publicOf(key: PrivateKey): Promise<PublicKey>;
