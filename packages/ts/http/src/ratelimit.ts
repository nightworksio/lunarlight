// What a service's rate-limit fields say: how many requests are left, and when there will be more,
// read as the Rust crate `lunarlight-http` reads them.
//
// No standard holds these yet, so each service writes them its own way. The reset is the field
// that differs most: one writes how long until it comes, another the moment it comes as seconds
// since 1970, a third that moment as an RFC 3339 timestamp, all under the one name. A count of
// seconds tells its two meanings apart by its size, as `MOMENT_FROM` says.

import { LAST, daysOf, httpDate, longestOf } from './date.ts';
import { type Headers, header } from './retry.ts';

/**
 * The longest value read. A count, a number of seconds or a timestamp is a few dozen bytes:
 * anything longer is none of them.
 */
const MOST = 64;

/**
 * The fewest seconds that are read as a moment, the seconds since 1970, rather than as a wait:
 * 10⁹, in September 2001. A wait this long, 31 years, is no wait a service asks for, and a moment
 * before it is one a reset has long passed, so no value is read wrongly either way.
 */
const MOMENT_FROM = 1e9;

/** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
const LONGEST = 18_446_744_073_709_551_616;

/** The largest count, as the Rust crate holds one in 64 bits. */
const MOST_COUNT = 18_446_744_073_709_551_615n;

/** The most an offset may be, in seconds: 25:59:59. */
const MOST_OFFSET = 93_599;

/**
 * A timestamp as RFC 3339 writes it, with what ISO 8601 also allows of it as the Rust crate reads
 * one: a year of six digits after a sign, the date and the time without their separators, a space
 * or a `t` between them, the time to the hour or the minute alone, a comma before the fraction,
 * and an offset to the hour or the second.
 */
const TIMESTAMP = new RegExp(
    '^(?:([+-])([0-9]{6})|([0-9]{4}))(-?)([0-9]{2})\\4([0-9]{2})[Tt ]' +
        '([0-9]{2})(?:(:?)([0-9]{2})(?:\\8([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?' +
        '(?:([Zz])|([+-])([0-9]{2})(?:(:?)([0-9]{2})(?:\\15([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?)$',
);

/** A moment: its seconds since 1970, and the nanoseconds after them. */
type Moment = readonly [seconds: number, nanos: number];

/**
 * How long until the service's rate limit lets another request through, in seconds, as the
 * rate-limit fields of `headers` say: the first of `RateLimit-Reset`, `X-RateLimit-Reset-After`,
 * which names the seconds to wait, and `X-RateLimit-Reset` that can be read.
 *
 * A reset is the seconds to wait, the moment the limit resets as seconds since 1970, or that
 * moment as an RFC 3339 timestamp or an HTTP date. The moment is measured from the response's
 * `Date`. Nothing where none is sent or none can be read, and nothing for a moment where the
 * response has no `Date` or the moment is before it.
 */
export function rateLimitReset(headers: Headers): number | undefined {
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

/** The reset the header `name` names, as a wait in seconds from when the response was sent. */
function resetOf(headers: Headers, name: string): number | undefined {
    // Each reading below holds the text to `MOST` bytes, and a timestamp is shorter than that.
    const text = header(headers, name)?.replace(/^[ \t]+|[ \t]+$/g, '');
    if (text === undefined) {
        return undefined;
    }
    const number = decimal(text);
    if (number === undefined) {
        const date = httpDate(text);
        const moment = timestamp(text) ?? (date === undefined ? undefined : [date, 0]);
        return moment === undefined ? undefined : until(headers, moment);
    }
    if (number < MOMENT_FROM) {
        return number;
    }
    if (number >= LAST + 1) {
        return undefined;
    }
    // From a billion on, a number's fraction is at most 1 - 2^-23 and rounds to fewer than a
    // billion nanoseconds.
    const whole = Math.floor(number);
    return until(headers, [whole, Math.round((number - whole) * 1e9)]);
}

/**
 * How long from the response's `Date` until `moment`, in seconds: nothing where it has no `Date`
 * or the moment is before it.
 */
function until(headers: Headers, [at, nanos]: Moment): number | undefined {
    const date = httpDate(header(headers, 'date') ?? '');
    return date === undefined || at < date ? undefined : at - date + nanos / 1e9;
}

/** The wait `text` names in seconds, whole or with a fraction: `30`, `1.5`. */
function seconds(text: string | undefined): number | undefined {
    const wait = text === undefined ? undefined : decimal(text);
    return wait !== undefined && wait < LONGEST ? wait : undefined;
}

/**
 * The number `text` writes in decimal digits, with a fraction where it has one, and nothing else:
 * no sign, no exponent, and none of the words a float may be spelled with, such as `inf`.
 */
function decimal(text: string): number | undefined {
    const trimmed = text.replace(/^[ \t]+|[ \t]+$/g, '');
    // A text of more than `MOST` code units is of more than `MOST` bytes, and one of fewer units
    // but more bytes holds a character that is no digit.
    return trimmed.length <= MOST && /^[0-9]+(?:\.[0-9]+)?$/.test(trimmed)
        ? Number(trimmed)
        : undefined;
}

/** The count `text` names, `0` or `4999`: digits alone, of at most what 64 bits hold. */
function count(text: string | undefined): bigint | undefined {
    const trimmed = (text ?? '').replace(/^[ \t]+|[ \t]+$/g, '');
    if (!/^[0-9]+$/.test(trimmed)) {
        return undefined;
    }
    const counted = BigInt(trimmed);
    return counted <= MOST_COUNT ? counted : undefined;
}

/** The moment the timestamp `text` names, where it names one with an offset. */
function timestamp(text: string): Moment | undefined {
    const found = TIMESTAMP.exec(text);
    if (found === null) {
        return undefined;
    }
    const [, sign, signed, plain, , month = '', day = '', hour = '', , minute, second] = found;
    const year = Number(signed ?? plain);
    if (sign === '-' && year === 0) {
        return undefined;
    }
    const [y, mo, d, h, mi, s] = [
        sign === '-' ? -year : year,
        Number(month),
        Number(day),
        Number(hour),
        Number(minute ?? 0),
        Number(second ?? 0),
    ];
    const offset = offsetOf(found);
    if (
        offset === undefined ||
        mo < 1 ||
        mo > 12 ||
        d < 1 ||
        d > longestOf(y, mo) ||
        h > 23 ||
        mi > 59 ||
        s > 60
    ) {
        return undefined;
    }
    const at = daysOf(y, mo, d) * 86_400 + h * 3600 + mi * 60 + Math.min(s, 59) - offset;
    // A year past 9999 is past the last moment, and one before -9999 before any `Date`, which
    // names a year of 0 or after: neither is read, as the Rust crate holds no such year.
    return at > LAST ? undefined : [at, nanosOf(found[11])];
}

/**
 * The offset a timestamp's parts name, in seconds east, its fraction of a second rounded: nothing
 * where it is more than 25:59:59.
 */
function offsetOf(found: RegExpExecArray): number | undefined {
    if (found[12] !== undefined) {
        return 0;
    }
    const [hours, minutes, seconds] = [found[14], found[16], found[17]].map((part) =>
        Number(part ?? 0),
    ) as [number, number, number];
    if (hours > 25 || minutes > 59 || seconds > 59) {
        return undefined;
    }
    const offset =
        hours * 3600 + minutes * 60 + seconds + (nanosOf(found[18]) >= 500_000_000 ? 1 : 0);
    return offset > MOST_OFFSET ? undefined : found[13] === '-' ? -offset : offset;
}

/** The nanoseconds a fraction's digits name, or 0 where it has none. */
function nanosOf(digits: string | undefined): number {
    return Number((digits ?? '').padEnd(9, '0'));
}
