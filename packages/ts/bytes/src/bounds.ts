/**
 * Throws a `RangeError` unless every one of `bounds` is a count: a whole number, and not negative.
 * Every reader's `Limits` holds its bounds as Rust's do, as counts, so a bound that is none is
 * refused where it is set, and is never read as a limit that every text passes or none does.
 */
export function counts(...bounds: readonly number[]): void {
    for (const bound of bounds) {
        if (!Number.isSafeInteger(bound) || bound < 0) {
            throw new RangeError(`a limit is a count, not ${String(bound)}`);
        }
    }
}
