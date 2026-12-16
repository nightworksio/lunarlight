// The less of two counts, taken without a comparison: a comparison that keeps the bound where the
// two are equal answers alike either way, so it says nothing a test could hold it to.

/**
 * The less of `a` and `b`, two counts here of nanoseconds or of 64 bits, far less than 2¹²⁸ apart:
 * their difference shifted past that many bits is all ones where it is negative and none where it
 * is not, so it masks the difference to itself or to nothing.
 */
export function least(a: bigint, b: bigint): bigint {
    const difference = a - b;
    return b + (difference & (difference >> 128n));
}
