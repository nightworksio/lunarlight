// The wait a response's `Retry-After` asks for, read as the Rust crate `lunarlight-http` reads it.

import { trimmedWhite, utf8 } from '@nightworksio/lunarlight-bytes';
import { readDecimalDuration } from '@nightworksio/lunarlight-units';

import { httpDate } from './date.ts';

/** A response's headers: each name and value, in the order they were received. */
export type Headers = readonly (readonly [string, string])[];

/** The longest count of seconds read: anything longer is no wait. */
const MOST = 64;

/** The nanoseconds in a second. */
export const NANOS = 1_000_000_000n;

/**
 * The value of the header `name` in `headers`, in any case of ASCII, where it was sent: the
 * first, where it was sent more than once. A second value of a header that has one is a sender
 * contradicting itself, not adding to what it said.
 */
export function header(headers: Headers, name: string): string | undefined {
    const wanted = lowered(name);
    return headers.find(([named]) => lowered(named) === wanted)?.[1];
}

/**
 * How long the `Retry-After` of a response with `headers` asks to wait, in seconds: the seconds it
 * names, or the time from the response's `Date` to the date it names.
 *
 * The seconds are decimal digits, with a fraction where a service writes one: `120`, `1.5`. No
 * sign, exponent or word is read as a number, and the number is read exactly as it is written, not
 * through a double, a part of a nanosecond taken as a whole one, so every language that reads the
 * field reads the same wait. The wait is the service's own word and has no ceiling: whoever waits decides how
 * long is too long. Nothing where it is not sent, names neither, or names a date before the
 * response's own or one where the response has no `Date`.
 */
export function retryAfter(headers: Headers): number | undefined {
    const value = header(headers, 'retry-after');
    if (value === undefined) {
        return undefined;
    }
    // Rust's `str::trim` takes Unicode's white space, which holds the spaces and tabs HTTP allows
    // around a field's value.
    const after = trimmedWhite(value);
    if (utf8(after).length <= MOST && /^\d+(?:\.\d+)?$/.test(after)) {
        return secondsOf(readDecimalDuration(after, 's'));
    }
    const at = httpDate(after);
    const date = httpDate(header(headers, 'date') ?? '');
    return at === undefined || date === undefined || at < date ? undefined : at - date;
}

/**
 * The seconds `nanos` is, as the number a wait is answered in. A wait as long as a number holds to
 * the millisecond, past four thousand centuries, is past any a service names.
 */
export function secondsOf(nanos: bigint | undefined): number | undefined {
    return nanos === undefined ? undefined : Number(nanos / NANOS) + Number(nanos % NANOS) / 1e9;
}

/** `name` in the lower case of ASCII alone, as a header's name is compared. */
function lowered(name: string): string {
    return name.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
}
