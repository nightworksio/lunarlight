// Reading a day out of the way a format writes it. A date that is not a day of the calendar is
// refused: parsers that roll an impossible component forward book 31 February on 3 March without a
// word, and a year written in two digits where four were asked for lands in the first century.

import { Flaw } from './refused.ts';
import { digits, trim } from './text.ts';

/** A day, written `YYYY-MM-DD`. */
export type Day = string;

/** The first year a file is believed to mean. */
const EARLIEST_YEAR = 1000;
const LATEST_YEAR = 9999;
const HALF_A_CENTURY = 50;
const HALF_A_YEAR = 6;

/** The day of `year`, `month` and `date`, where the calendar has it. */
export function day(year: number, month: number, date: number): Day | Flaw {
    const long = [31, leap(year) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
    if (
        year < EARLIEST_YEAR ||
        year > LATEST_YEAR ||
        long === undefined ||
        date < 1 ||
        date > long
    ) {
        return Flaw.DATE;
    }
    return `${year}-${String(month).padStart(2, '0')}-${String(date).padStart(2, '0')}`;
}

function leap(year: number): boolean {
    return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

/** The year and the month of `day`. */
export function parts(day: Day): [year: number, month: number] {
    return [Number(day.slice(0, 4)), Number(day.slice(5, 7))];
}

/** The number `text` writes in ASCII digits alone, or nothing. */
export function number(text: string): number | undefined {
    return text !== '' && digits(text) ? Number(text) : undefined;
}

/** The four-digit year of `twoDigits`, the one within fifty years of `around`. */
export function century(twoDigits: number, around: number): number {
    const candidate = Math.trunc(around / 100) * 100 + twoDigits;
    if (candidate - around > HALF_A_CENTURY) {
        return candidate - 100;
    }
    return around - candidate > HALF_A_CENTURY ? candidate + 100 : candidate;
}

/**
 * How the year of an entry date written without one differs from its value date's: one back where
 * the entry is booked in a month more than half a year after the value date's, and one on where
 * more than half a year before it.
 */
export function entryYearOffset(entryMonth: number, valueMonth: number): number {
    const gap = entryMonth - valueMonth;
    if (gap > HALF_A_YEAR) {
        return -1;
    }
    return gap < -HALF_A_YEAR ? 1 : 0;
}

/** Two digits, as a number. */
export function two(text: string): number | Flaw {
    return (text.length === 2 ? number(text) : undefined) ?? Flaw.DATE;
}

/** The `YYMMDD` of SWIFT, its century the one around `around`. */
export function swift(text: string, around: number): Day | Flaw {
    const year = number(text.slice(0, 2));
    const [month, date] = [two(text.slice(2, 4)), two(text.slice(4))];
    if (text.length < 4 || year === undefined || month instanceof Flaw || date instanceof Flaw) {
        return Flaw.DATE;
    }
    return day(century(year, around), month, date);
}

/** The `DDMMYY` of CODA, its century the one around `around`. */
export function coda(text: string, around: number): Day | Flaw {
    const [date, month, year] = [two(text.slice(0, 2)), two(text.slice(2, 4)), two(text.slice(4))];
    if (text.length < 4 || date instanceof Flaw || month instanceof Flaw || year instanceof Flaw) {
        return Flaw.DATE;
    }
    return day(century(year, around), month, date);
}

/** An ISO 8601 day, `YYYY-MM-DD`, or the day of a time written after it with a `T`. */
export function iso(text: string): Day | Flaw {
    const trimmed = trim(text);
    const [date, time] =
        trimmed.length >= 10 ? [trimmed.slice(0, 10), trimmed.slice(10)] : [trimmed, ''];
    if (time !== '' && !time.startsWith('T')) {
        return Flaw.DATE;
    }
    return patterned('YYYY-MM-DD', date);
}

/**
 * The day `text` writes as `pattern` says: `Y`, `M` and `D` are the digits of the year, the month
 * and the day, `#` a digit that is passed over, and any other character itself.
 */
export function patterned(pattern: string, text: string): Day | Flaw {
    const found = Array.from(text);
    const expected = Array.from(pattern);
    if (found.length !== expected.length) {
        return Flaw.DATE;
    }
    const read = { Y: 0, M: 0, D: 0 };
    for (const [at, wanted] of expected.entries()) {
        // As many characters were found as the pattern has.
        const glyph = String(found[at]);
        const digit = /^\d$/.test(glyph);
        if (wanted === 'Y' || wanted === 'M' || wanted === 'D') {
            if (!digit) {
                return Flaw.DATE;
            }
            read[wanted] = read[wanted] * 10 + Number(glyph);
        } else if (wanted === '#' ? !digit : glyph !== wanted) {
            return Flaw.DATE;
        }
    }
    return day(read.Y, read.M, read.D);
}

/** The `M/D/YYYY` of an American export, or an ISO day. */
export function slashed(text: string): Day | Flaw {
    const trimmed = trim(text);
    const parts = trimmed.split('/');
    if (parts.length !== 3) {
        return iso(trimmed);
    }
    const [month = '', date = '', year = ''] = parts;
    if (month.length > 2 || date.length > 2 || year.length !== 4) {
        return Flaw.DATE;
    }
    const [y, m, d] = [number(year), number(month), number(date)];
    return y === undefined || m === undefined || d === undefined ? Flaw.DATE : day(y, m, d);
}
