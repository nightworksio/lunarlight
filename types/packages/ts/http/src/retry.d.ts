/** A response's headers: each name and value, in the order they were received. */
export type Headers = readonly (readonly [string, string])[];
/** The nanoseconds in a second. */
export declare const NANOS = 1000000000n;
/**
 * The value of the header `name` in `headers`, in any case of ASCII, where it was sent: the
 * first, where it was sent more than once. A second value of a header that has one is a sender
 * contradicting itself, not adding to what it said.
 */
export declare function header(headers: Headers, name: string): string | undefined;
/** Every value of the header `name` in `headers`, in any case of ASCII, in the order sent. */
export declare function headerValues(headers: Headers, name: string): string[];
/**
 * How long the `Retry-After` of a response with `headers` asks to wait, in nanoseconds, as the
 * Rust crate's `Duration` holds it: the seconds it names, or the time from the response's `Date` to
 * the date it names.
 *
 * The seconds are decimal digits, with a fraction where a service writes one: `120`, `1.5`. No
 * sign, exponent or word is read as a number, and the number is read exactly as it is written, not
 * through a double, a part of a nanosecond taken as a whole one, so every language that reads the
 * field reads the same wait, to the nanosecond: a number of seconds would hold no more than its 53
 * bits, and `8389202.894` would come out a millisecond short. The wait is the service's own word
 * and has no ceiling: whoever waits decides how long is too long. Nothing where it is not sent,
 * names neither, or names a date before the response's own or one where the response has no
 * `Date`.
 */
export declare function retryAfter(headers: Headers): bigint | undefined;
