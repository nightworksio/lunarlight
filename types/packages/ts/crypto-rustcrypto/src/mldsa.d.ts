import type { Bytes } from '../../bytes/src/index.ts';
import type { KeyKind } from '../../crypto/src/index.ts';
/**
 * Whether `signature` is the signature of `message` by the ML-DSA key of the kind `kind` that is
 * encoded as `key`, with an empty context.
 */
export declare function mlDsaHolds(kind: KeyKind, key: Bytes, message: Bytes, signature: Bytes): boolean;
/**
 * Whether `signature` is the signature of `message` in `context` by the ML-DSA key of the kind
 * `kind` that is encoded as `key`, as FIPS 204's `ML-DSA.Verify` answers it: the one check the
 * ports make, with the context FIPS 204's own vectors give, so that those vectors hold this very
 * code.
 */
export declare function mlDsaHoldsIn(kind: KeyKind, key: Bytes, context: Bytes, message: Bytes, signature: Bytes): boolean;
/**
 * The response `z` of the coefficients `written`, each written as `γ1 - z`, and taken modulo `Q`;
 * or nothing where one is not below `γ1 - β` either way, as a signature's response always is.
 */
export declare function responseOf(written: Int32Array, gamma1Bits: number, beta: number): Int32Array | undefined;
/**
 * The places of the hints of each of `rows` rows that `written` holds, at most `most` in all, as
 * `HintBitUnpack` reads them, or nothing where they are not written in their one way: each row's
 * places rising, its end no less than the one before and at most `most`, and the places past the
 * last one zero. Read any other way, one signature would have more than one spelling.
 */
export declare function hintsOf(written: Bytes, rows: number, most: number): Set<number>[] | undefined;
/**
 * The coefficient three bytes draw, as `CoeffFromThreeBytes`: a number of 23 bits, the top bit of
 * the third byte dropped, or nothing where it is not below `Q`.
 */
export declare function fromThreeBytes(first: number, second: number, third: number): number | undefined;
/**
 * The high bits of `r`, moved one step where `hint` says to, as FIPS 204's `UseHint`: `r` is split
 * as `Decompose` splits it, into a multiple of `2γ2` and a remainder in `(-γ2, γ2]`, with the one
 * multiple that would reach `Q - 1` taken as zero. `Decompose` takes one from the remainder then,
 * which leaves it no greater than zero either way, and that is all a hint asks of it.
 */
export declare function highBits(r: number, hint: boolean, gamma2: number): number;
