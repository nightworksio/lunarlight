// The wait a response's `Retry-After` asks for, read as the Rust crate `lunarlight-http` reads it.

import { httpDate } from './date.ts';

/** A response's headers: each name and value, in the order they were received. */
export type Headers = readonly (readonly [string, string])[];

/** The characters Rust's `str::trim` takes from either end: Unicode's white space. */
const WHITE =
    '[\\u0009-\\u000d\\u0020\\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]';
const TRIMMED = new RegExp(`^${WHITE}+|${WHITE}+$`, 'g');

/** The longest count of seconds read: anything longer is no wait. */
const MOST = 64;

/** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
const LONGEST = 18_446_744_073_709_551_616;

const ENCODER = new TextEncoder();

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
 * sign, exponent or word is read as a number, so every language that reads the field reads the
 * same wait. The wait is the service's own word and has no ceiling: whoever waits decides how
 * long is too long. Nothing where it is not sent, names neither, or names a date before the
 * response's own or one where the response has no `Date`.
 */
export function retryAfter(headers: Headers): number | undefined {
    const after = header(headers, 'retry-after')
        ?.replace(TRIMMED, '')
        .replace(/^[ \t]+|[ \t]+$/g, '');
    if (after === undefined) {
        return undefined;
    }
    if (ENCODER.encode(after).length <= MOST && /^[0-9]+(?:\.[0-9]+)?$/.test(after)) {
        const seconds = Number(after);
        return seconds < LONGEST ? seconds : undefined;
    }
    const at = httpDate(after);
    const date = httpDate(header(headers, 'date') ?? '');
    return at === undefined || date === undefined || at < date ? undefined : at - date;
}

/** `name` in the lower case of ASCII alone, as a header's name is compared. */
function lowered(name: string): string {
    return name.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
}
