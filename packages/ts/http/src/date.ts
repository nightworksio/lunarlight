// The moment an HTTP date names (RFC 9110, section 5.6.7), as `Date` and `Retry-After` write it:
// `Sun, 06 Nov 1994 08:49:37 GMT`, and the moment an RFC 5322 date names, as mail and RSS write
// it, each read as the Rust crate `lunarlight-http` reads it.
//
// That form, IMF-fixdate, is read with what RFC 5322 also allows of it, such as a zone written as
// `+0000`, an obsolete zone's name, seconds left out and a comment after the zone. The weekday has
// to be one, but it is not held against the date: it says nothing the date does not, and services
// copy examples that name the wrong one.

import { LATEST_TIMESTAMP, cut, longerThan, lower, trimmed } from '@nightworksio/lunarlight-shared';
import { days } from '@nightworksio/lunarlight-calendar';

/** The longest date read: the form a sender writes is 29 bytes, and anything far longer is not a date. */
const MOST_DATE_BYTES = 64;

/**
 * The names of the days of the week, from Monday, as HTTP spells them: the crate's table of them,
 * `DATE.WEEKDAYS`, which is what its writer writes. A date may open with one.
 */
export const WEEKDAY_NAMES: readonly string[] = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/** The names of the months, as HTTP spells them: the crate's table of them, `DATE.MONTHS`. */
export const MONTH_NAMES: readonly string[] = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'May',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Oct',
    'Nov',
    'Dec',
];

/** The names a date may open with. */
const WEEKDAYS: ReadonlySet<string> = new Set(WEEKDAY_NAMES);

/** The names a date of mail may open with, in lower case, as they are read in any case. */
const MAIL_WEEKDAYS: ReadonlySet<string> = new Set(WEEKDAY_NAMES.map((weekday) => lower(weekday)));

/** The names of the months in lower case, as they are read in any case. */
const MONTHS = MONTH_NAMES.map((month) => lower(month));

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

/** The first second of the year 0, the first whose year is four digits. */
const FIRST = -62_167_219_200;

/**
 * The second `seconds` since 1970 as an HTTP date (RFC 9110, section 5.6.7), in IMF-fixdate, the one
 * form a sender may write: a part of a second is left out. Nothing where it is before the year 0, or
 * past the last moment a timestamp of this package holds, at the end of the year 9999.
 */
export function writeHttpDate(seconds: number): string | undefined {
    return seconds >= FIRST && seconds < LATEST_TIMESTAMP + 1
        ? fixdate(Math.floor(seconds))
        : undefined;
}

/**
 * The whole second `seconds` since 1970 in the form of an IMF-fixdate, `Sun, 06 Nov 1994 08:49:37
 * GMT`, with the crate's names of the days and the months. It is written from those names and not
 * by the host's `toUTCString`, so that what a twin writes rests on the crate's table alone. A year
 * before the year 0 is written with a `-` before its four digits, as the crate writes a cookie's
 * `Expires`: no sender writes one, and {@link writeHttpDate} leaves it out.
 */
export function fixdate(seconds: number): string {
    const at = new Date(seconds * 1000);
    const year = at.getUTCFullYear();
    const day = String(WEEKDAY_NAMES[(at.getUTCDay() + 6) % 7]);
    const month = String(MONTH_NAMES[at.getUTCMonth()]);
    const written = `${year < 0 ? '-' : ''}${String(Math.abs(year)).padStart(4, '0')}`;
    const time = [at.getUTCHours(), at.getUTCMinutes(), at.getUTCSeconds()].map(twoDigits);
    return `${day}, ${twoDigits(at.getUTCDate())} ${month} ${written} ${time.join(':')} GMT`;
}

/** `value`, from 0 to 99, in two digits. */
function twoDigits(value: number): string {
    return String(value).padStart(2, '0');
}

/** The seconds since 1970 that `text` names, or nothing where it is no date. */
export function httpDate(text: string): number | undefined {
    let date = trimmed(text, ' \t');
    if (longerThan(date, MOST_DATE_BYTES)) {
        return undefined;
    }
    const weekday = cut(date, ',');
    if (weekday !== undefined) {
        if (!WEEKDAYS.has(weekday[0]) || weekday[1].includes(',')) {
            return undefined;
        }
        // The space after the comma is read past as a date of mail reads past it.
        date = weekday[1];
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
    if (/^\d/.test(date)) {
        return read(date);
    }
    const weekday = lower(date.slice(0, 3));
    const comma = /^[ \t\n\f\r]*,/.exec(date.slice(3));
    return MAIL_WEEKDAYS.has(weekday) && comma !== null
        ? read(date.slice(3 + comma[0].length))
        : undefined;
}

function read(text: string): number | undefined {
    const found = DATE.exec(text);
    if (found === null) {
        return undefined;
    }
    // Every group but the seconds' is in each date that is read.
    const [, day, month, written, hour, minute, second, zone, rest] = [...found] as [
        string,
        string,
        string,
        string,
        string,
        string,
        string | undefined,
        string,
        string,
    ];
    if (!commentAlone(rest)) {
        return undefined;
    }
    const months = MONTHS.indexOf(lower(month));
    const offset = offsetOf(zone);
    const year = yearOf(written);
    const [d, h, m] = [day, hour, minute].map(Number) as [number, number, number];
    const s = second === undefined ? 0 : Number(second);
    // A month there is not, or a day past its last, is no date, and counts to nothing.
    const count = days(year, months + 1, d);
    if (offset === undefined || count === undefined || h > 23 || m > 59 || s > 60) {
        return undefined;
    }
    const at = count * 86_400 + h * 3600 + m * 60 + Math.min(s, 59) - offset;
    return at <= LATEST_TIMESTAMP ? at : undefined;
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
    // A zone is five characters at most, so a sign and four digits are the whole of it.
    const numeric = /([+-])(\d{2})(\d{2})/.exec(zone);
    if (numeric !== null) {
        const [hours, minutes] = [Number(numeric[2]), Number(numeric[3])];
        if (hours > 25 || minutes > 59) {
            return undefined;
        }
        return (numeric[1] === '-' ? -1 : 1) * (hours * 3600 + minutes * 60);
    }
    const name = lower(zone);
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
    let depth = 0;
    let escaped = false;
    for (const [at, character] of trimmed.split('').entries()) {
        if (escaped) {
            escaped = false;
        } else if (character === '\\') {
            escaped = true;
        } else if (character === '(') {
            depth++;
        } else if (character === ')') {
            depth--;
            if (depth === 0) {
                return /^[ \t\n\f\r]*$/.test(trimmed.slice(at + 1));
            }
        }
    }
    return false;
}
