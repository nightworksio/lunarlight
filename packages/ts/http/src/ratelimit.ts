// What a service's rate-limit fields say: how many requests are left, and when there will be more,
// read as the Rust crate `lunarlight-http` reads them.
//
// No standard holds these yet, so each service writes them its own way. The reset is the field
// that differs most: one writes how long until it comes, another the moment it comes as seconds
// since 1970, a third that moment as an RFC 3339 timestamp, all under the one name. A count of
// seconds tells its two meanings apart by its size, as `MOMENT_FROM` says. A number of seconds is
// read exactly as it is written, as `units` reads a number of a unit in decimal, and not through a
// double, so every language reads the same wait.

import { LATEST_TIMESTAMP, longerThan } from '@nightworksio/lunarlight-bytes';
import { readDecimalDuration } from '@nightworksio/lunarlight-units';

import { httpDate } from './date.ts';
import { type Headers, NANOS, header } from './retry.ts';
import { type Timestamp, timestamp } from './timestamp.ts';
import { trimmed } from './trim.ts';

/**
 * The longest value read. A count, a number of seconds or a timestamp is a few dozen bytes:
 * anything longer is none of them.
 */
const MOST = 64;

/**
 * The fewest seconds that are read as a moment, the seconds since 1970, rather than as a wait:
 * 10⁹, in September 2001, in nanoseconds. A wait this long, 31 years, is no wait a service asks
 * for, and a moment before it is one a reset has long passed, so no value is read wrongly either
 * way.
 */
const MOMENT_FROM = 1_000_000_000n * NANOS;

/** The first moment past the latest timestamp the Rust crate holds, in nanoseconds. */
const PAST_LATEST = BigInt(LATEST_TIMESTAMP + 1) * NANOS;

/** The largest count, as the Rust crate holds one in 64 bits. */
const MOST_COUNT = 18_446_744_073_709_551_615n;

/** The spaces and tabs a field's value may have around it. */
const SPACE = /[ \t]/;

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
 * Whether the service's rate limit says no request is left, as `RateLimit-Remaining` or else
 * `X-RateLimit-Remaining` counts them: the first of the two that is a count.
 */
export function noneLeft(headers: Headers): boolean {
    for (const name of ['ratelimit-remaining', 'x-ratelimit-remaining']) {
        const left = count(header(headers, name));
        if (left !== undefined) {
            return left === 0n;
        }
    }
    return false;
}

/** The reset the header `name` names, as a wait in nanoseconds from when the response was sent. */
function resetOf(headers: Headers, name: string): bigint | undefined {
    const value = header(headers, name);
    if (value === undefined) {
        return undefined;
    }
    const text = trimmed(value, SPACE);
    if (longerThan(text, MOST)) {
        return undefined;
    }
    const number = decimal(text);
    if (number === undefined) {
        const date = httpDate(text);
        const moment = timestamp(text) ?? (date === undefined ? undefined : [date, 0]);
        return moment === undefined ? undefined : until(headers, moment);
    }
    const length = readDecimalDuration(number, 's');
    if (length === undefined || length < MOMENT_FROM) {
        return length;
    }
    if (length >= PAST_LATEST) {
        return undefined;
    }
    return until(headers, [Number(length / NANOS), Number(length % NANOS)]);
}

/**
 * How long from the response's `Date` until `moment`, in nanoseconds: nothing where it has no
 * `Date` or the moment is before it.
 */
function until(headers: Headers, [at, nanos]: Timestamp): bigint | undefined {
    const date = httpDate(header(headers, 'date') ?? '');
    return date === undefined || at < date ? undefined : BigInt(at - date) * NANOS + BigInt(nanos);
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
    // A text of more than `MOST` code units is of more than `MOST` bytes, and one of fewer units
    // but more bytes holds a character that is no digit.
    return digits.length <= MOST && /^\d+(?:\.\d+)?$/.test(digits) ? digits : undefined;
}

/**
 * The count `text` names, `0` or `4999`: digits alone, between spaces and tabs, of at most what 64
 * bits hold, as HTTP writes a count of requests or a length.
 */
export function count(text: string | undefined): bigint | undefined {
    const digits = trimmed(text ?? '', SPACE);
    if (!/^\d+$/.test(digits)) {
        return undefined;
    }
    const counted = BigInt(digits);
    return counted <= MOST_COUNT ? counted : undefined;
}
