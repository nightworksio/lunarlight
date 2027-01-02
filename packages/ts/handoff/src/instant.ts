/**
 * An instant as the module's JSON writes one: the milliseconds since 1970 a `Date` holds, within an
 * object that names them, so that a count in another unit is refused and never read as another time.
 */
export interface Instant {
    readonly milliseconds: number;
}

/**
 * `at` as a request hands it to the module. One no timestamp of the Rust crates holds, which the
 * module refuses, is for the package to answer before it asks.
 */
export function instantOf(at: Date): Instant {
    return { milliseconds: at.getTime() };
}

/** The date of `instant`, as an answer of the module writes one. */
export function dateOf(instant: Instant): Date {
    return new Date(instant.milliseconds);
}
