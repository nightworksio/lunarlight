import { type Bytes } from '../../bytes/src/index.ts';
import { type Curve } from '../../crypto/src/index.ts';
/**
 * Whether `scalar`, read big-endian, is a scalar of `curve`: as long as the curve's private values,
 * not zero, and below its order.
 */
export declare function isScalar(curve: Curve, scalar: Uint8Array): boolean;
/** The PKCS#8 WebCrypto imports `scalar`, a scalar of `curve`, from, with no point in it. */
export declare function unpaired(curve: Curve, scalar: Bytes): Bytes;
/** The bytes a coordinate of a JWK writes, in base64url as every runtime writes it. */
export declare function coordinate(written: unknown): Bytes;
/** The point of `key`, uncompressed: `0x04`, then `x` and `y`. */
export declare function pointOf(key: CryptoKey): Promise<Bytes>;
