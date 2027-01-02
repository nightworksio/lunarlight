// The wait a response's `Retry-After` asks for, read as the Rust crate `lunarlight-http` reads it.

import { lower, trimmedWhite, utf8 } from '@nightworksio/lunarlight-shared';
import { readDecimalDuration } from '@nightworksio/lunarlight-units';

import { httpDate } from './date.ts';

/** A response's headers: each name and value, in the order they were received. */
export type Headers = readonly (readonly [string, string])[];

/** The longest count of seconds read: anything longer is no wait. */
const MOST_VALUE_BYTES = 64;

/** The nanoseconds in a second. */
export const NANOS = 1_000_000_000n;

/**
 * The value of the header `name` in `headers`, in any case of ASCII, where it was sent: the
 * first, where it was sent more than once. A second value of a header that has one is a sender
 * contradicting itself, not adding to what it said.
 */
export function header(headers: Headers, name: string): string | undefined {
    const wanted = lower(name);
    return headers.find(([named]) => lower(named) === wanted)?.[1];
}

/** Every value of the header `name` in `headers`, in any case of ASCII, in the order sent. */
export function headerValues(headers: Headers, name: string): string[] {
    const wanted = lower(name);
    return headers.filter(([named]) => lower(named) === wanted).map(([, value]) => value);
}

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
export function retryAfter(headers: Headers): bigint | undefined {
    const value = header(headers, 'retry-after');
    if (value === undefined) {
        return undefined;
    }
    // Rust's `str::trim` takes Unicode's white space, which holds the spaces and tabs HTTP allows
    // around a field's value.
    const after = trimmedWhite(value);
    if (utf8(after).length <= MOST_VALUE_BYTES && /^\d+(?:\.\d+)?$/.test(after)) {
        return readDecimalDuration(after, 's');
    }
    const at = httpDate(after);
    const written = header(headers, 'date');
    const date = written === undefined ? undefined : httpDate(written);
    return at === undefined || date === undefined || at < date
        ? undefined
        : BigInt(at - date) * NANOS;
}
