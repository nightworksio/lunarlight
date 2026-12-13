/**
 * `value`, where it is a count: a whole number, and not negative, as Rust's `usize` is. A
 * `RangeError` otherwise, whose message names `what` as the caller words it and the value it was
 * given, so that every package refuses a count in the same words.
 */
export function counted(value: number, what: string): number {
    if (!Number.isSafeInteger(value) || value < 0) {
        throw new RangeError(`${what} is a count, not ${String(value)}`);
    }
    return value;
}

/**
 * `bounds`, where every one of them is a count: a whole number, and not negative; a `RangeError`
 * where one is not. Every reader's `Limits` holds its bounds as Rust's do, as counts, so a bound
 * that is none is refused where it is set, and is never read as a limit that every text passes or
 * none does.
 */
export function counts<const Bounds extends readonly number[]>(...bounds: Bounds): Bounds {
    for (const bound of bounds) {
        counted(bound, 'a limit');
    }
    return bounds;
}
