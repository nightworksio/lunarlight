import { type Bytes, type Random } from '../../bytes/src/index.ts';
import { type Sealing, type SharedKey } from '../../crypto/src/index.ts';
import { SecretBytes } from '../../secret/src/index.ts';
/**
 * `plain` sealed under `key` as `sealing` says, as the `Sealer` port seals it: the 12 bytes of a
 * nonce drawn from `random`, the ciphertext and the 16 bytes of the tag, with the cipher the
 * sealing names, under the key HKDF-SHA256 derives from the key's bytes with no salt and
 * `sealingInfo`'s info, the bound data as the associated data. It throws a `CryptoError` of
 * `unsealable` where `random` gives no nonce.
 */
export declare function seal(key: SharedKey, sealing: Sealing, plain: Bytes, random?: Random): Promise<Bytes>;
/**
 * What `sealed` holds, sealed under `key` as `sealing` says, as a secret with no name. It throws a
 * `CryptoError` of `unsealed` where it was sealed under another key, for another purpose, bound to
 * other data, with another cipher, or changed since, and where it is too short to be a nonce and
 * a tag.
 */
export declare function open(key: SharedKey, sealing: Sealing, sealed: Bytes): Promise<SecretBytes>;
