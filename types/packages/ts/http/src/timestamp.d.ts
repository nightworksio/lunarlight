import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP } from '../../bytes/src/index.ts';
export { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP };
/**
 * The moment `text` names, as RFC 3339 writes one with what ISO 8601 also allows of it and any
 * RFC 9557 annotations: the nanoseconds since 1970 in a `bigint`, as `Temporal.Instant` holds them,
 * since a float holds no nanoseconds this far from 1970 and a `Date` no more than milliseconds. A
 * second of 60, a leap second, is read as 59, as the Rust crate reads one. Nothing where it names
 * none with an offset, or one before {@link EARLIEST_TIMESTAMP} or after the last nanosecond of
 * {@link LATEST_TIMESTAMP}.
 */
export declare function timestamp(text: string): bigint | undefined;
