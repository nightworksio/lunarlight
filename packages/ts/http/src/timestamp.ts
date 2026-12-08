// An RFC 3339 timestamp, read as the Rust crate `lunarlight-http` reads one, to the nanosecond.
//
// A service writes a moment this way in a rate limit's reset, and an API in its answers, so every
// package that reads one reads it here and reads it alike.

import { LAST, daysOf, longestOf } from './date.ts';

/**
 * A moment: its whole seconds since 1970, and the nanoseconds after them. Two numbers, because a
 * float holds no nanoseconds this far from 1970, and a `Date` no more than milliseconds.
 */
export type Timestamp = readonly [seconds: number, nanos: number];

/**
 * The earliest moment that is read, in seconds since 1970, as the Rust crate's timestamps hold one:
 * -009999-01-02T01:59:59Z.
 */
export const EARLIEST_TIMESTAMP = -377_705_023_201;

/** The last second that is read, as the Rust crate's timestamps hold one: 9999-12-30T22:00:00Z. */
export const LATEST_TIMESTAMP: number = LAST;

/** The most an offset may be, in seconds: 25:59:59. */
const MOST_OFFSET = 93_599;

/**
 * A date as a timestamp writes it: a year of four digits, or of six after a sign, then its month
 * and its day, with a `-` before each or before neither. Its groups are the first six.
 */
const DATE_PART = String.raw`(?:([+-])(\d{6})|(\d{4}))(-?)(\d{2})\4(\d{2})`;

/**
 * A time as a timestamp writes it: to the hour, the minute or the second, with a `:` before each
 * or before neither, and a fraction of its second after a point or a comma. Its groups are the
 * seventh to the eleventh.
 */
const TIME_PART = String.raw`(\d{2})(?:(:?)(\d{2})(?:\8(\d{2})(?:[.,](\d{1,9}))?)?)?`;

/**
 * An offset as a timestamp writes it: `Z`, or a sign and the hours, then the minutes and the
 * seconds as a time writes them. Its groups are the twelfth to the eighteenth.
 */
const OFFSET_PART = String.raw`(?:([Zz])|([+-])(\d{2})(?:(:?)(\d{2})(?:\15(\d{2})(?:[.,](\d{1,9}))?)?)?)`;

/**
 * A timestamp as RFC 3339 writes it, with what ISO 8601 also allows of it as the Rust crate reads
 * one: a year of six digits after a sign, the date and the time without their separators, a space
 * or a `t` between them, the time to the hour or the minute alone, a comma before the fraction,
 * and an offset to the hour or the second; and after it, any RFC 9557 annotations, which
 * {@link annotated} reads.
 */
const TIMESTAMP = new RegExp(String.raw`^${DATE_PART}[Tt ]${TIME_PART}${OFFSET_PART}(\[[^\n]*)?$`);

/** A part of a time zone's name in an annotation, as RFC 9557 writes one. */
const ZONE_PART = String.raw`[_.A-Za-z][_.+\-0-9A-Za-z]*`;

/** A time zone's offset in an annotation, to the minute. */
const ZONE_OFFSET = /^\[!?[+-](\d{2})(?::(\d{2})|(\d{2}))?\]/;

/** The first part of a time zone's name in an annotation, which may be a key's instead. */
const ZONE_FIRST = new RegExp(String.raw`^\[!?${ZONE_PART}`);

/** A time zone's name in an annotation. */
const ZONE_NAME = new RegExp(String.raw`^\[!?${ZONE_PART}(?:/${ZONE_PART})*\]`);

/** An annotation of a key and its values, flagged `!` where it is critical. */
const ANNOTATION = /^\[(!?)[_a-z][_\-0-9a-z]*=[0-9A-Za-z]+(?:-[0-9A-Za-z]+)*\]/;

/**
 * The moment `text` names, as RFC 3339 writes one with what ISO 8601 also allows of it and any
 * RFC 9557 annotations: its seconds since 1970 and the nanoseconds after them, from 0 to
 * 999 999 999. A second of 60, a leap second, is read as 59, as the Rust crate reads one. Nothing
 * where it names none with an offset, or one before {@link EARLIEST_TIMESTAMP} or after the last
 * nanosecond of {@link LATEST_TIMESTAMP}.
 */
export function timestamp(text: string): Timestamp | undefined {
    const found = TIMESTAMP.exec(text);
    if (found === null || !annotated(found[19] ?? '')) {
        return undefined;
    }
    const [, sign, signed, plain, , month = '', day = '', hour = '', , minute, second] = found;
    const year = Number(signed ?? plain);
    // A year with a sign is written in six digits, and none of them is a year less than zero.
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
    // A year of six digits may be far past either end, and is not read: the Rust crate holds no
    // such moment.
    return at < EARLIEST_TIMESTAMP || at > LATEST_TIMESTAMP ? undefined : [at, nanosOf(found[11])];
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
    if (offset > MOST_OFFSET) {
        return undefined;
    }
    return found[13] === '-' ? -offset : offset;
}

/**
 * Whether `rest`, what follows a timestamp, is RFC 9557's annotations as the Rust crate takes them:
 * first a time zone, by its name or its offset to the minute, critical or not, and then keys with
 * their values, none of them critical, as none is acted on. A time zone is read and not held
 * against the offset, which alone says the moment.
 */
function annotated(rest: string): boolean {
    if (rest === '') {
        return true;
    }
    let at = 0;
    const offset = ZONE_OFFSET.exec(rest);
    const first = ZONE_FIRST.exec(rest);
    if (/^\[!?[+-]/.test(rest)) {
        if (offset === null || Number(offset[1]) > 25 || Number(offset[2] ?? offset[3] ?? 0) > 59) {
            return false;
        }
        at = offset[0].length;
    } else if (first === null) {
        return false;
    } else if (rest[first[0].length] !== '=') {
        // A name followed by `=` is a key: there is no time zone, and the key is read below.
        const zone = ZONE_NAME.exec(rest);
        if (zone === null) {
            return false;
        }
        at = zone[0].length;
    }
    while (at < rest.length) {
        const annotation = ANNOTATION.exec(rest.slice(at));
        if (annotation === null || annotation[1] === '!') {
            return false;
        }
        at += annotation[0].length;
    }
    return true;
}

/** The nanoseconds a fraction's digits name, or 0 where it has none. */
function nanosOf(digits: string | undefined): number {
    return Number((digits ?? '').padEnd(9, '0'));
}
