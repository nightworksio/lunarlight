// What this package knows of P-256 and P-384 beside WebCrypto: each curve's order, which a private
// scalar is below, and the PKCS#8 WebCrypto imports a scalar alone from, to work out its point.

import { type Bytes, fromLenientBase64, hex, joined } from '@nightworksio/lunarlight-bytes';
import {
    type Curve,
    P256_UNPAIRED_PKCS8_PREFIX,
    curveLength,
} from '@nightworksio/lunarlight-crypto';

/** The order of each curve: a scalar of it is below it. */
const ORDERS: Readonly<Record<Curve, bigint>> = {
    'P-256': 0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551n,
    'P-384':
        0xffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973n,
};

/**
 * A PKCS#8 of RFC 5915's `ECPrivateKey` on each curve up to its scalar, with no public key in it,
 * which WebCrypto imports and works the point out from: P-256's the crypto package's, as every
 * implementation imports one.
 */
const UNPAIRED: Readonly<Record<Curve, Bytes>> = {
    'P-256': P256_UNPAIRED_PKCS8_PREFIX,
    'P-384': fromLenientBase64('ME4CAQAwEAYHKoZIzj0CAQYFK4EEACIENzA1AgEBBDA='),
};

/**
 * Whether `scalar`, read big-endian, is a scalar of `curve`: as long as the curve's private values,
 * not zero, and below its order.
 */
export function isScalar(curve: Curve, scalar: Uint8Array): boolean {
    const value = BigInt(`0x0${hex(scalar)}`);
    return scalar.length === curveLength(curve) && value > 0n && value < ORDERS[curve];
}

/** The PKCS#8 WebCrypto imports `scalar`, a scalar of `curve`, from, with no point in it. */
export function unpaired(curve: Curve, scalar: Bytes): Bytes {
    return joined([UNPAIRED[curve], scalar]);
}

/** The bytes a coordinate of a JWK writes, in base64url as every runtime writes it. */
export function coordinate(written: unknown): Bytes {
    return fromLenientBase64(String(written).replaceAll('-', '+').replaceAll('_', '/'));
}

/** The point of `key`, uncompressed: `0x04`, then `x` and `y`. */
export async function pointOf(key: CryptoKey): Promise<Bytes> {
    const written = await crypto.subtle.exportKey('jwk', key);
    return joined([Uint8Array.of(4), coordinate(written.x), coordinate(written.y)]);
}
