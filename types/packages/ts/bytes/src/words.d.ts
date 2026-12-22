/** `word` turned left by `by` bits, from 0 to 31, as an unsigned 32-bit number. */
export declare function turned32(word: number, by: number): number;
/**
 * The 64-bit word `high`:`low` turned left by `by` bits, from 0 to 63, as its high and its low
 * half, each unsigned. A turn right by `n` is one left by `64 - n`.
 */
export declare function turned64(high: number, low: number, by: number): [number, number];
/**
 * `value`, a whole number from 0 to 2^53 − 1, as the high and the low half of a 64-bit word: the
 * high half is whole, and the low one its remainder, as a length is written in eight bytes.
 */
export declare function halves(value: number): [number, number];
