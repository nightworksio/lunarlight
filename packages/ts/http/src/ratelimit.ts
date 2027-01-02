// What a service's rate-limit fields say: how many requests are left, and when there will be more,
// read as the Rust crate `lunarlight-http` reads them.
//
// No standard holds these yet, so each service writes them its own way. The reset is the field
// that differs most: one writes how long until it comes, another the moment it comes as seconds
// since 1970, a third that moment as an RFC 3339 timestamp, all under the one name. A count of
// seconds tells its two meanings apart by its size, as `MOMENT_FROM` says. A number of seconds is
// read exactly as it is written, as `units` reads a number of a unit in decimal, and not through a
// double, so every language reads the same wait.

import {
    LATEST_INSTANT,
    longerThan,
    MOST_U64,
    nanosAt,
    trimmed,
} from '@nightworksio/lunarlight-shared';
import { readDecimalDuration } from '@nightworksio/lunarlight-units';

import { httpDate } from './date.ts';
import { type Headers, NANOS, header } from './retry.ts';
import { timestamp } from './timestamp.ts';

/**
 * The longest value read. A count, a number of seconds or a timestamp is a few dozen bytes:
 * anything longer is none of them.
 */
const MOST_VALUE_BYTES = 64;

/**
 * The fewest seconds that are read as a moment, the seconds since 1970, rather than as a wait:
 * 10⁹, in September 2001, in nanoseconds. A wait this long, 31 years, is no wait a service asks
 * for, and a moment before it is one a reset has long passed, so no value is read wrongly either
 * way.
 */
const MOMENT_FROM = 1_000_000_000n * NANOS;

/** The spaces and tabs a field's value may have around it. */
const SPACE = ' \t';

/**
 * How long until the service's rate limit lets another request through, in nanoseconds, as the
 * rate-limit fields of `headers` say: the first of `RateLimit-Reset`, `X-RateLimit-Reset-After`,
 * which names the seconds to wait, and `X-RateLimit-Reset` that can be read.
 *
 * A reset is the seconds to wait, the moment the limit resets as seconds since 1970, or that
 * moment as an RFC 3339 timestamp or an HTTP date. The moment is measured from the response's
 * `Date`. Nothing where none is sent or none can be read, and nothing for a moment where the
 * response has no `Date` or the moment is before it.
 */
export function rateLimitReset(headers: Headers): bigint | undefined {
    return (
        resetOf(headers, 'ratelimit-reset') ??
        seconds(header(headers, 'x-ratelimit-reset-after')) ??
        resetOf(headers, 'x-ratelimit-reset')
    );
}

/**
 * How many more requests the service's rate limit lets through before it resets, as
 * `RateLimit-Remaining` or else `X-RateLimit-Remaining` counts them: the first of the two that is a
 * count, and nothing where neither is.
 */
export function remaining(headers: Headers): bigint | undefined {
    for (const name of ['ratelimit-remaining', 'x-ratelimit-remaining']) {
        const left = count(header(headers, name));
        if (left !== undefined) {
            return left;
        }
    }
    return undefined;
}

/** Whether the service's rate limit says no request is left, as {@link remaining} counts them. */
export function noneLeft(headers: Headers): boolean {
    return remaining(headers) === 0n;
}

/** The reset the header `name` names, as a wait in nanoseconds from when the response was sent. */
function resetOf(headers: Headers, name: string): bigint | undefined {
    const value = header(headers, name);
    if (value === undefined) {
        return undefined;
    }
    const text = trimmed(value, SPACE);
    if (longerThan(text, MOST_VALUE_BYTES)) {
        return undefined;
    }
    const number = decimal(text);
    if (number === undefined) {
        const date = httpDate(text);
        const moment = timestamp(text) ?? (date === undefined ? undefined : nanosAt(date));
        return moment === undefined ? undefined : until(headers, moment);
    }
    const length = readDecimalDuration(number, 's');
    if (length === undefined || length < MOMENT_FROM) {
        return length;
    }
    // A moment past the last one the Rust crate holds is no moment it reads.
    return length > LATEST_INSTANT ? undefined : until(headers, length);
}

/**
 * How long from the response's `Date` until `moment`, nanoseconds since 1970, in nanoseconds:
 * nothing where it has no `Date` or the moment is before it.
 */
function until(headers: Headers, moment: bigint): bigint | undefined {
    const written = header(headers, 'date');
    const date = written === undefined ? undefined : httpDate(written);
    if (date === undefined) {
        return undefined;
    }
    const wait = moment - nanosAt(date);
    return wait < 0n ? undefined : wait;
}

/** The wait `text` names in seconds, whole or with a fraction, `30` or `1.5`, in nanoseconds. */
function seconds(text: string | undefined): bigint | undefined {
    const number = text === undefined ? undefined : decimal(text);
    return number === undefined ? undefined : readDecimalDuration(number, 's');
}

/**
 * The number `text` writes in decimal digits, with a fraction where it has one, and nothing else:
 * no sign, no exponent, and none of the words a float may be spelled with, such as `inf`. It is
 * the text of the number, without the spaces and tabs around it.
 */
function decimal(text: string): string | undefined {
    const digits = trimmed(text, SPACE);
    // A text of more than `MOST_VALUE_BYTES` code units is of more than as many bytes, and one of
    // fewer units but more bytes holds a character that is no digit.
    return digits.length <= MOST_VALUE_BYTES && /^\d+(?:\.\d+)?$/.test(digits) ? digits : undefined;
}

/**
 * The count `text` names, `0` or `4999`: digits alone, between spaces and tabs, of at most what 64
 * bits hold, as HTTP writes a count of requests or a length.
 */
export function count(text: string | undefined): bigint | undefined {
    if (text === undefined) {
        return undefined;
    }
    const digits = trimmed(text, SPACE);
    if (!/^\d+$/.test(digits)) {
        return undefined;
    }
    const counted = BigInt(digits);
    // A count is no more than the 64 bits the Rust crate holds one in.
    return counted <= MOST_U64 ? counted : undefined;
}
