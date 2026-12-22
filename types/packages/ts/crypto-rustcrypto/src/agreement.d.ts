import type { Bytes } from '../../bytes/src/index.ts';
import { type AgreementPrivateKey, AgreementPublicKey, SharedKey } from '../../crypto/src/index.ts';
/** Whether the 32 bytes `scalar`, read big-endian, are a scalar of the curve: not zero, and below its order. */
export declare function takes(scalar: Uint8Array): boolean;
/** The key WebCrypto holds for `scalar`, or nothing where it is none of the curve's. */
export declare function privateKey(scalar: Bytes): Promise<CryptoKey | undefined>;
/** The key WebCrypto holds for `scalar`, which is one of the curve's. */
export declare function imported(scalar: Bytes): Promise<CryptoKey>;
/** The key WebCrypto holds for `point`, or nothing where it is not on the curve. */
export declare function publicKey(point: Bytes): Promise<CryptoKey | undefined>;
/** The public half of `key`, uncompressed: `0x04`, then `x` and `y`. */
export declare function half(key: CryptoKey): Promise<AgreementPublicKey>;
/** The secret `key` agrees with `other`. */
export declare function agree(key: CryptoKey, other: CryptoKey): Promise<Bytes>;
/**
 * The secret `key` agrees with `other`, as a shared key that is named after no secret, as Rust's
 * agreed secret is not: refused where `other` is not on the curve or `key` is not a scalar of it.
 */
export declare function agreed(key: AgreementPrivateKey, other: AgreementPublicKey): Promise<SharedKey>;
/** The public half of `key`: refused where it is not a scalar of the curve. */
export declare function agreementPublic(key: AgreementPrivateKey): Promise<AgreementPublicKey>;
/** Throws `error`, where an expression is wanted. */
export declare function throwing(error: Error): never;
