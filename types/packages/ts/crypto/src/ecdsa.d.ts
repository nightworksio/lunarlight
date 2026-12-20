import type { Bytes } from '../../bytes/src/index.ts';
import { type Curve } from './algorithm.ts';
/**
 * The signature the DER `Ecdsa-Sig-Value` `der` holds, as `r` and `s` at the full length of
 * `curve`.
 *
 * Nothing is answered where `der` is not one `SEQUENCE` of two positive `INTEGER`s in their
 * shortest form with nothing after them, or where either is longer than the curve: no signature on
 * the curve is written so, and a second spelling of a signature is a second signature to whatever
 * remembers the ones it has seen. Whether the two numbers are a signature at all is the verifier's
 * to say.
 */
export declare function signatureFromDer(curve: Curve, der: Bytes): Bytes | undefined;
/**
 * The signature `fixed`, which is `r` and `s` at the full length of `curve`, as the DER of an
 * `Ecdsa-Sig-Value`. Nothing is answered where `fixed` is not exactly as long as the two are on
 * the curve.
 */
export declare function signatureToDer(curve: Curve, fixed: Bytes): Bytes | undefined;
