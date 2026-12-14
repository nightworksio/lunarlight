// Words of 32 and of 64 bits, as the hashes and ciphers written here by hand work on them.
//
// A number holds 32 bits for its bitwise operators, and a bigint is many times slower, so a 64-bit
// word is held as its two 32-bit halves, the high one and the low one. How a package lays the
// halves out, in a `DataView` or interleaved in a `Uint32Array`, is its own: what is shared is the
// arithmetic on them, which allocates nothing but its answer.

/** 2^32: one more than the largest half. */
const HALF = 0x1_00_00_00_00;

/** `word` turned left by `by` bits, from 0 to 31, as an unsigned 32-bit number. */
export function turned32(word: number, by: number): number {
    return ((word << by) | (word >>> (32 - by))) >>> 0;
}

/**
 * The 64-bit word `high`:`low` turned left by `by` bits, from 0 to 63, as its high and its low
 * half, each unsigned. A turn right by `n` is one left by `64 - n`.
 */
export function turned64(high: number, low: number, by: number): [number, number] {
    // Past 32 bits, the halves change places first.
    const swapped = (by & 32) !== 0;
    const top = swapped ? low : high;
    const bottom = swapped ? high : low;
    const left = by & 31;
    if (left === 0) {
        return [top >>> 0, bottom >>> 0];
    }
    return [
        ((top << left) | (bottom >>> (32 - left))) >>> 0,
        ((bottom << left) | (top >>> (32 - left))) >>> 0,
    ];
}

/**
 * `value`, a whole number from 0 to 2^53 − 1, as the high and the low half of a 64-bit word: the
 * high half is whole, and the low one its remainder, as a length is written in eight bytes.
 */
export function halves(value: number): [number, number] {
    return [Math.floor(value / HALF), value % HALF];
}
