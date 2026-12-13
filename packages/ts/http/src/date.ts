// The moment an HTTP date names (RFC 9110, section 5.6.7), as `Date` and `Retry-After` write it:
// `Sun, 06 Nov 1994 08:49:37 GMT`, and the moment an RFC 5322 date names, as mail and RSS write
// it, each read as the Rust crate `lunarlight-http` reads it.
//
// That form, IMF-fixdate, is read with what RFC 5322 also allows of it, such as a zone written as
// `+0000`, an obsolete zone's name, seconds left out and a comment after the zone. The weekday has
// to be one, but it is not held against the date: it says nothing the date does not, and services
// copy examples that name the wrong one.

import { days, LATEST_TIMESTAMP, longerThan } from '@nightworksio/lunarlight-bytes';

import { trimmed } from './trim.ts';

/** The longest date read: the form a sender writes is 29 bytes, and anything far longer is not a date. */
const MOST = 64;

/** The names a date may open with, as HTTP spells them. */
const WEEKDAYS: ReadonlySet<string> = new Set(['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']);

/** The names a date of mail may open with, in lower case, as they are read in any case. */
const MAIL_WEEKDAYS: ReadonlySet<string> = new Set(
    [...WEEKDAYS].map((weekday) => weekday.toLowerCase()),
);

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];

/** The obsolete zones RFC 5322 names, by their offset in hours. */
const ZONES: Readonly<Record<string, number>> = {
    ut: 0,
    gmt: 0,
    z: 0,
    est: -5,
    edt: -4,
    cst: -6,
    cdt: -5,
    mst: -7,
    mdt: -6,
    pst: -8,
    pdt: -7,
};

/** What RFC 5322 reads as space between the parts of a date: ASCII's space characters. */
const S = String.raw`[ \t\n\f\r]`;

const DATE = new RegExp(
    String.raw`^${S}*(\d{1,2})${S}+([A-Za-z]{3})${S}+(\d{2,4})${S}+(\d{2})${S}*:${S}*(\d{2})` +
        String.raw`(?:${S}*:${S}*(\d{2})${S}+|${S}+)([+-]\d{4}|[^ \t\n\f\r]{1,5})([^]*)$`,
);

/** The seconds since 1970 that `text` names, or nothing where it is no date. */
export function httpDate(text: string): number | undefined {
    let date = trimmed(text, /[ \t]/);
    if (longerThan(date, MOST)) {
        return undefined;
    }
    const comma = date.indexOf(',');
    if (comma >= 0) {
        const rest = date.slice(comma + 1);
        if (!WEEKDAYS.has(date.slice(0, comma)) || rest.includes(',')) {
            return undefined;
        }
        date = rest.replace(/^[ \t]+/, '');
    }
    return mailDate(date);
}

/**
 * The seconds since 1970 that `text` names as an RFC 5322 date, as mail and RSS write it, read
 * leniently, or nothing where it is no date.
 *
 * The day of the week may be left out, and where it is written it has to be one, in any case,
 * followed by a comma, but it is not held against the date: a writer gets the day wrong more often
 * than the date, and the date is what is meant.
 */
export function mailDate(text: string): number | undefined {
    const date = text.replace(/^[ \t\n\f\r]+/, '');
    if (date === '' || /^\d/.test(date)) {
        return read(date);
    }
    const weekday = date.slice(0, 3).replace(/[A-Z]/g, (capital) => capital.toLowerCase());
    const rest = /^[ \t\n\f\r]*,([^]*)$/.exec(date.slice(3));
    return MAIL_WEEKDAYS.has(weekday) && rest !== null ? read(rest[1] ?? '') : undefined;
}

function read(text: string): number | undefined {
    const found = DATE.exec(text);
    if (found === null) {
        return undefined;
    }
    // Every group but the seconds' is in each date that is read.
    const [, day, month = '', written = '', hour, minute, second = '0', zone = '', rest = ''] =
        found;
    if (!commentAlone(rest)) {
        return undefined;
    }
    const months = MONTHS.indexOf(month.toLowerCase());
    const offset = offsetOf(zone);
    const year = yearOf(written);
    const [d, h, m, s] = [day, hour, minute, second].map(Number) as [
        number,
        number,
        number,
        number,
    ];
    if (
        offset === undefined ||
        d < 1 ||
        d > longestOf(year, months + 1) ||
        h > 23 ||
        m > 59 ||
        s > 60
    ) {
        return undefined;
    }
    const at = days(year, months + 1, d) * 86_400 + h * 3600 + m * 60 + Math.min(s, 59) - offset;
    return at <= LATEST_TIMESTAMP ? at : undefined;
}

/**
 * How many days the month `month` of `year` has, or none where there is no such month. The year 0
 * is one, as the proleptic calendar has it.
 */
export function longestOf(year: number, month: number): number {
    const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
    return [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1] ?? 0;
}

/**
 * The year `digits` names: an obsolete one of two digits from 1950 to 2049, and one of three from
 * 1900, as RFC 5322 reads them.
 */
function yearOf(digits: string): number {
    const year = Number(digits);
    if (digits.length === 2) {
        return year <= 49 ? year + 2000 : year + 1900;
    }
    return digits.length === 3 ? year + 1900 : year;
}

/** The offset `zone` names, in seconds, or nothing where it names none. */
function offsetOf(zone: string): number | undefined {
    const numeric = /^([+-])(\d{2})(\d{2})$/.exec(zone);
    if (numeric !== null) {
        const [hours, minutes] = [Number(numeric[2]), Number(numeric[3])];
        if (hours > 25 || minutes > 59) {
            return undefined;
        }
        return (numeric[1] === '-' ? -1 : 1) * (hours * 3600 + minutes * 60);
    }
    const name = zone.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
    const known = ZONES[name];
    if (known !== undefined) {
        return known * 3600;
    }
    // A military zone of one letter, and a name of three letters or more that is not known, are
    // each read as `-0000`, as RFC 5322 asks in section 4.3.
    return /^(?:[a-ik-z]|[a-z]{3,})$/.test(name) ? 0 : undefined;
}

/** Whether `rest`, what follows the zone, is space and at most one comment. */
function commentAlone(rest: string): boolean {
    const trimmed = rest.replace(/^[ \t\n\f\r]+/, '');
    if (trimmed === '') {
        return true;
    }
    if (!trimmed.startsWith('(')) {
        return false;
    }
    let depth = 1;
    let escaped = false;
    let at = 1;
    for (; at < trimmed.length && depth > 0; at++) {
        const character = trimmed.charAt(at);
        if (escaped) {
            escaped = false;
        } else if (character === '\\') {
            escaped = true;
        } else if (character === ')') {
            depth--;
        } else if (character === '(') {
            depth++;
        }
    }
    return depth === 0 && /^[ \t\n\f\r]*$/.test(trimmed.slice(at));
}
