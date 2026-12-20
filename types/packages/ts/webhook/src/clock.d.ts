/**
 * `now` in milliseconds. One that cannot be named, or that is no time, is the earliest there is,
 * which every signed time is outside the tolerance of.
 */
export declare function instant(now: Date): number;
/**
 * The whole second {@link instant} reads `now` as, counted from 1970 and rounded down as bytes'
 * `secondInDate` counts it and the Rust crate's clock does: half a second before 1970 is the second
 * before it.
 */
export declare function secondAt(now: Date): number;
/** The instant nearest to `at`, in milliseconds, that can be named. */
export declare function nearest(at: number): number;
