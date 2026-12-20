/** The earliest second a timestamp holds, since 1970: -009999-01-02T01:59:59Z. */
export declare const EARLIEST_TIMESTAMP = -377705023201;
/** The last second a timestamp holds, since 1970: 9999-12-30T22:00:00Z. */
export declare const LATEST_TIMESTAMP = 253402207200;
/** {@link EARLIEST_TIMESTAMP} in milliseconds. */
export declare const EARLIEST_TIMESTAMP_MILLIS: number;
/** The last millisecond a timestamp holds, the last of {@link LATEST_TIMESTAMP}'s second. */
export declare const LATEST_TIMESTAMP_MILLIS: number;
/**
 * The whole seconds since 1970 `date` is in, as a Rust crate's timestamp counts them, truncated
 * toward 1970; nothing where it is no moment a timestamp holds: an Invalid Date, or one before
 * {@link EARLIEST_TIMESTAMP_MILLIS} or past {@link LATEST_TIMESTAMP_MILLIS}.
 */
export declare function secondsOf(date: Date): number | undefined;
