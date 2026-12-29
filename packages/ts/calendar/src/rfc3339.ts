// A date, a time and a moment as RFC 3339 writes each, told apart from a text that is none, as the
// Rust crate's `is_date`, `is_time` and `is_date_time` tell them. A reader that takes a moment from
// a stranger's document, as an event's `time` or a schema's `date-time` format is, asks here, so
// every package takes the same texts.

import { daysIn } from './calendar.ts';

/** RFC 3339's `full-date`: a year, a month and a day, each of ASCII's digits alone. */
const DATES = /^(\d{4})-(\d{2})-(\d{2})$/u;

/**
 * RFC 3339's `full-time`: an hour, a minute and a second, a fraction where one is written, and the
 * offset from UTC, `Z` or a sign, hours and minutes. Its letters are in either case.
 */
const TIMES = /^(\d{2}):(\d{2}):(\d{2})(?:\.\d+)?(?:[Zz]|([+-])(\d{2}):(\d{2}))$/u;

/**
 * Whether `text` is a `full-date` of RFC 3339: a year, a month and a day of that month, which
 * February of a leap year counts 29 of.
 */
export function isDate(text: string): boolean {
    return matched(DATES.exec(text), dayOf);
}

/**
 * Whether `text` is a `full-time` of RFC 3339: an hour, a minute and a second, its fraction, and its
 * offset from UTC, a leap second taken where UTC adds one.
 */
export function isTime(text: string): boolean {
    return matched(TIMES.exec(text), timeOf);
}

/**
 * Whether `text` is a `date-time` of RFC 3339: a `full-date`, which is ten characters long, a `T` in
 * either case, and a `full-time`.
 */
export function isDateTime(text: string): boolean {
    return 'Tt'.includes(text.charAt(10)) && isDate(text.slice(0, 10)) && isTime(text.slice(11));
}

/** Whether `found` matched, and `read` takes the groups it holds. */
function matched(
    found: RegExpExecArray | null,
    read: (groups: readonly (string | undefined)[]) => boolean,
): boolean {
    return found !== null && read(found.slice(1));
}

/** The number the group at `index` of `groups` writes, or 0 where it is not written. */
function numberAt(groups: readonly (string | undefined)[], index: number): number {
    return Number(groups[index] ?? 0);
}

/** Whether the year, month and day `groups` holds are a day of that month. */
function dayOf(groups: readonly (string | undefined)[]): boolean {
    const day = numberAt(groups, 2);
    return day >= 1 && day <= daysIn(numberAt(groups, 0), numberAt(groups, 1));
}

/**
 * Whether the hour, minute and second `groups` holds, then the sign, hours and minutes of the
 * offset, are a time. A second of 60 is a leap second, which UTC adds after 23:59:59 alone, so it
 * is taken where the time less its offset is 23:59. An offset of `Z` writes none of its three, and
 * is 0.
 */
function timeOf(groups: readonly (string | undefined)[]): boolean {
    const [hour, minute, second, hours, minutes] = [0, 1, 2, 4, 5].map((index) =>
        numberAt(groups, index),
    ) as [number, number, number, number, number];
    if (hour > 23 || minute > 59 || second > 60 || hours > 23 || minutes > 59) {
        return false;
    }
    const offset = (groups[3] === '-' ? -1 : 1) * (hours * 60 + minutes);
    const day = 24 * 60;
    return second !== 60 || (((hour * 60 + minute - offset) % day) + day) % day === 23 * 60 + 59;
}
