// The two forms an ECDSA signature is written in, and each made from the other.
//
// A signature is two integers, `r` and `s`. JWS, HTTP Message Signatures and WebCrypto write each at
// the full length of the curve, one after the other. X.509, TLS and the `Signature` header of older
// HTTP signatures write the DER of an `Ecdsa-Sig-Value` (RFC 3279, section 2.2.3), a `SEQUENCE` of
// the two as `INTEGER`s. A reader of such a format converts at its own edge, through here.

import type { Bytes } from '@nightworksio/lunarlight-shared';

import { type Curve, curveLength } from './algorithm.ts';
import { Reader, SEQUENCE, integer, whole, write } from './der.ts';

/**
 * The signature the DER `Ecdsa-Sig-Value` `der` holds, as `r` and `s` at the full length of
 * `curve`.
 *
 * Nothing is answered where `der` is not one `SEQUENCE` of two positive `INTEGER`s in their
 * shortest form with nothing after them, or where either is longer than the curve: no signature on
 * the curve is written so. Whether the two numbers are a signature at all is the verifier's to say.
 *
 * One spelling does not make a signature the name of what it signs. Where `r` and `s` hold, `r` and
 * the curve's order less `s` do too, and whoever sees the first works out the second. FIPS 186-5
 * takes both, and so does every verifier here. Whatever remembers what it has seen goes by what was
 * signed.
 */
export function signatureFromDer(curve: Curve, der: Bytes): Bytes | undefined {
    const length = curveLength(curve);
    const numbers = new Reader(whole(der, SEQUENCE));
    const r = numbers.unsigned();
    const s = numbers.unsigned();
    if (r === undefined || s === undefined || !numbers.empty()) {
        return undefined;
    }
    if (r.length > length || s.length > length) {
        return undefined;
    }
    const fixed = new Uint8Array(2 * length);
    fixed.set(r, length - r.length);
    fixed.set(s, 2 * length - s.length);
    return fixed;
}

/**
 * The signature `fixed`, which is `r` and `s` at the full length of `curve`, as the DER of an
 * `Ecdsa-Sig-Value`. Nothing is answered where `fixed` is not exactly as long as the two are on
 * the curve.
 */
export function signatureToDer(curve: Curve, fixed: Bytes): Bytes | undefined {
    const length = curveLength(curve);
    if (fixed.length !== 2 * length) {
        return undefined;
    }
    return write(SEQUENCE, integer(fixed.subarray(0, length)), integer(fixed.subarray(length)));
}
