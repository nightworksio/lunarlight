/**
 * The most Rust's `u64` holds, 2^64 − 1: the bound of every number a crate reads as one, which a
 * twin holds a `bigint` to, so that no package spells it again.
 */
export declare const MOST_U64: bigint;
/** The least Rust's `i64` holds, −2^63. */
export declare const LEAST_I64: bigint;
/** The most Rust's `i64` holds, 2^63 − 1. */
export declare const MOST_I64: bigint;
/**
 * The less of `a` and `b`, two integers less than 2^128 apart, as every count of 64 bits is:
 * their difference shifted past 128 bits is all ones where it is negative and none where it is
 * not, so it masks the difference to itself or to nothing.
 *
 * It is taken without a comparison: a comparison that keeps the bound where the two are equal
 * answers alike either way, so it says nothing a test could hold it to.
 */
export declare function least(a: bigint, b: bigint): bigint;
/**
 * `value`, where it is a count: a whole number, and not negative, as Rust's `usize` is, and at most
 * `most` where there is a most, as a count Rust holds in fewer bits is. A `RangeError` otherwise,
 * whose message names `what` as the caller words it, the most where there is one, and the value it
 * was given, so that every package refuses a count in the same words.
 */
export declare function counted(value: number, what: string, most?: number): number;
/**
 * `count` and the word for what it counts, `one` where it is one and `ones` where it is any other:
 * `1 byte`, `0 bytes`, `2 bytes`. A message says a limit so, the same in every language.
 */
export declare function numbered(count: number, one: string, ones: string): string;
/**
 * Whether `value` is a whole number from `least` to `most`, both held: what a parameter, a field
 * of a date or a count read from a number of JSON is held to.
 */
export declare function wholeWithin(value: number, least: number, most: number): boolean;
/**
 * `bounds`, where every one of them is a count: a whole number, and not negative; a `RangeError`
 * where one is not. Every reader's `Limits` holds its bounds as Rust's do, as counts, so a bound
 * that is none is refused where it is set, and is never read as a limit that every text passes or
 * none does.
 */
export declare function counts<const Bounds extends readonly number[]>(...bounds: Bounds): Bounds;
