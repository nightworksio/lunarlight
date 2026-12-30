// An RFC 3339 timestamp, read as the Rust crate `lunarlight-http` reads one, to the nanosecond.
//
// A service writes a moment this way in a rate limit's reset, and an API in its answers, so every
// package that reads one reads it here and reads it alike.

import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP, nanosAt } from '@nightworksio/lunarlight-shared';
import { days } from '@nightworksio/lunarlight-calendar';

// The earliest moment that is read, -009999-01-02T01:59:59Z, and the last second, 9999-12-30T22:00:00Z,
// are the bounds of the Rust crate's timestamps, held once in `shared`.
export { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP };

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

/** What a part of a time zone's name in an annotation starts with, as RFC 9557 writes one. */
const ZONE_STARTS = /[_.A-Za-z]/;

/** What the rest of a part of a time zone's name is made of. */
const ZONE_GOES_ON = /[_.+\-0-9A-Za-z]/;

/** What the key of an annotation starts with. */
const KEY_STARTS = /[_a-z]/;

/** What the rest of the key of an annotation is made of. */
const KEY_GOES_ON = /[_\-0-9a-z]/;

/** What a value of an annotation is made of; its values are parted by `-`. */
const VALUE = /[0-9A-Za-z]/;

/**
 * The moment `text` names, as RFC 3339 writes one with what ISO 8601 also allows of it and any
 * RFC 9557 annotations: the nanoseconds since 1970 in a `bigint`, as `Temporal.Instant` holds them,
 * since a float holds no nanoseconds this far from 1970 and a `Date` no more than milliseconds. A
 * second of 60, a leap second, is read as 59, as the Rust crate reads one. Nothing where it names
 * none with an offset, or one before {@link EARLIEST_TIMESTAMP} or after the last nanosecond of
 * {@link LATEST_TIMESTAMP}.
 */
export function timestamp(text: string): bigint | undefined {
    const found = TIMESTAMP.exec(text);
    if (found === null || !annotated(found[19] ?? '')) {
        return undefined;
    }
    // The month, the day and the hour are in each timestamp that is read.
    const [, sign, signed, plain, , month, day, hour, , minute, second] = found;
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
    // A month past 12, or of 0, or a day past a month's last, is no date, and counts to nothing.
    const count = days(y, mo, d);
    if (offset === undefined || count === undefined || h > 23 || mi > 59 || s > 60) {
        return undefined;
    }
    const at = count * 86_400 + h * 3600 + mi * 60 + Math.min(s, 59) - offset;
    // A year of six digits may be far past either end, and is not read: the Rust crate holds no
    // such moment.
    return at < EARLIEST_TIMESTAMP || at > LATEST_TIMESTAMP
        ? undefined
        : nanosAt(at) + BigInt(nanosOf(found[11]));
}

/**
 * The offset a timestamp's parts name, in seconds east, its fraction of a second rounded: nothing
 * where it is more than 25:59:59.
 */
function offsetOf(found: RegExpExecArray): number | undefined {
    // A `Z` names no hours, minutes or seconds, and so the offset 0.
    const [hours, minutes, seconds] = [found[14], found[16], found[17]].map((part) =>
        Number(part ?? 0),
    ) as [number, number, number];
    // An hour past 25 is past the most an offset may be, which is held to below.
    if (minutes > 59 || seconds > 59) {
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
    // No annotation at all is no time zone, which ends where it starts.
    let at = offsetEnd(rest) ?? zoneEnd(rest);
    // Anything else that opens with a bracket is read as a key, and refused as none.
    while (at !== undefined && at < rest.length) {
        at = annotation(rest, at);
    }
    return at !== undefined;
}

/**
 * Where the offset in brackets that opens `rest` ends: nothing where it is no offset of at most 25
 * hours and 59 minutes.
 */
function offsetEnd(rest: string): number | undefined {
    // Sticky, the offset is read where `rest` opens, and the pattern is made anew for each.
    const offset = /\[!?[+-](\d{2})(?::(\d{2})|(\d{2}))?\]/y.exec(rest);
    if (offset === null || Number(offset[1]) > 25 || Number(offset[2] ?? offset[3] ?? 0) > 59) {
        return undefined;
    }
    return offset[0].length;
}

/**
 * Where the time zone named in brackets that opens `rest` ends: 0 where no name opens it, and
 * nothing where its bracket is not closed after the name.
 */
function zoneEnd(rest: string): number | undefined {
    const start = rest.startsWith('[!') ? 2 : 1;
    let end = zonePart(rest, start);
    // A name followed by `=` is a key: there is no time zone, and the key is read after it.
    if (end <= start || rest.charAt(end) === '=') {
        return 0;
    }
    while (rest.charAt(end) === '/' && zonePart(rest, end + 1) > end + 1) {
        end = zonePart(rest, end + 1);
    }
    return rest.charAt(end) === ']' ? end + 1 : undefined;
}

/** How many characters from `at` of `text` are each one `allowed` takes. */
function run(text: string, at: number, allowed: RegExp): number {
    let end = at;
    while (allowed.test(text.charAt(end))) {
        end++;
    }
    return end - at;
}

/**
 * Where the part of a time zone's name at `at` of `text` ends, or `at` where none starts there. The
 * parts, the keys and the values are read a run of characters at a time: a pattern that repeats a
 * part takes a frame of the engine's stack for each, and gives up on some millions.
 */
function zonePart(text: string, at: number): number {
    return ZONE_STARTS.test(text.charAt(at)) ? at + 1 + run(text, at + 1, ZONE_GOES_ON) : at;
}

/**
 * Where the annotation of a key and its values at `at` of `text` ends, or nothing where none
 * starts there or it is critical: a `!` is no start of a key.
 */
function annotation(text: string, at: number): number | undefined {
    if (text.charAt(at) !== '[' || !KEY_STARTS.test(text.charAt(at + 1))) {
        return undefined;
    }
    let end = at + 2 + run(text, at + 2, KEY_GOES_ON);
    if (text.charAt(end) !== '=') {
        return undefined;
    }
    // The `=` before the first value, and the `-` before each after it.
    do {
        const value = run(text, end + 1, VALUE);
        if (value === 0) {
            return undefined;
        }
        end += 1 + value;
    } while (text.charAt(end) === '-');
    return text.charAt(end) === ']' ? end + 1 : undefined;
}

/** The nanoseconds a fraction's digits name, or 0 where it has none. */
function nanosOf(digits: string | undefined): number {
    return Number((digits ?? '').padEnd(9, '0'));
}
