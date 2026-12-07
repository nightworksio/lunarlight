// Dates as HTTP and RFC 2822 write them, read as the Rust crate's reader (jiff's) reads them.

import { lower } from '@nightworksio/lunarlight-bytes';

const WEEKDAYS = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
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

/** A reader of a date, from its start, that throws where the text is not one. */
class Cursor {
    at = 0;
    readonly #text: string;

    constructor(text: string) {
        this.#text = text;
    }

    get rest(): string {
        return this.#text.slice(this.at);
    }

    /** Passes over white space, and says whether there was any. */
    space(): boolean {
        const start = this.at;
        while (/^[ \t\n\f\r]/.test(this.rest)) {
            this.at += 1;
        }
        return this.at > start;
    }

    /** White space, which must be there. */
    needSpace(): void {
        if (!this.space()) {
            throw new RangeError();
        }
    }

    /** The number the next `count` characters write, from `least` to `most`. */
    number(count: number, least: number, most: number): number {
        const digits = this.rest.slice(0, count);
        this.at += count;
        const value = Number(digits);
        if (!new RegExp(`^\\d{${count}}$`).test(digits) || value < least || value > most) {
            throw new RangeError();
        }
        return value;
    }

    /** Which of `names` the next three letters are, in any case. */
    name(names: readonly string[]): number {
        const found = names.indexOf(lower(this.rest.slice(0, 3)));
        if (found < 0 || !/^[a-zA-Z]{3}/.test(this.rest)) {
            throw new RangeError();
        }
        this.at += 3;
        return found;
    }

    expect(character: string): void {
        if (!this.rest.startsWith(character)) {
            throw new RangeError();
        }
        this.at += 1;
    }
}

/**
 * The moment the RFC 2822 date `text` names, in milliseconds since 1970, or nothing where it names
 * none: a weekday that agrees with the date where there is one, a year of two digits read as 2000
 * to 2049 or 1950 to 1999, seconds where they are written, a zone as `+hhmm` or by an obsolete
 * name, and a comment after it.
 */
export function rfc2822(text: string): number | undefined {
    try {
        return read(new Cursor(text));
    } catch {
        return undefined;
    }
}

function read(cursor: Cursor): number {
    if (cursor.rest === '') {
        throw new RangeError();
    }
    cursor.space();
    let weekday: number | undefined;
    if (!/^\d/.test(cursor.rest)) {
        if (cursor.rest.length < 4) {
            throw new RangeError();
        }
        weekday = cursor.name(WEEKDAYS);
        cursor.space();
        cursor.expect(',');
        cursor.space();
    }
    const day = cursor.number(/^\d\d/.test(cursor.rest) ? 2 : 1, 1, 31);
    cursor.needSpace();
    if (cursor.rest.length < 3) {
        throw new RangeError();
    }
    const month = cursor.name(MONTHS);
    cursor.needSpace();
    const digits = /^\d{0,4}/.exec(cursor.rest)?.[0].length ?? 0;
    if (digits < 2) {
        throw new RangeError();
    }
    const written = cursor.number(digits, 0, 9999);
    const year =
        digits === 4 ? written : digits === 2 && written <= 49 ? written + 2000 : written + 1900;
    cursor.needSpace();
    const hour = cursor.number(2, 0, 23);
    cursor.space();
    cursor.expect(':');
    cursor.space();
    const minute = cursor.number(2, 0, 59);
    let second = 0;
    const spaced = cursor.space();
    if (cursor.rest.startsWith(':')) {
        cursor.expect(':');
        cursor.space();
        second = Math.min(cursor.number(2, 0, 60), 59);
        cursor.needSpace();
    } else if (!spaced) {
        throw new RangeError();
    }
    const date = new Date(0);
    date.setUTCFullYear(year, month, day);
    date.setUTCHours(hour, minute, second, 0);
    if (date.getUTCDate() !== day || (weekday !== undefined && date.getUTCDay() !== weekday)) {
        throw new RangeError();
    }
    const offset = zone(cursor);
    cursor.space();
    comment(cursor);
    if (cursor.rest !== '') {
        throw new RangeError();
    }
    return date.getTime() - offset * 60_000;
}

/** The zone's offset from UTC, in minutes. */
function zone(cursor: Cursor): number {
    const sign = cursor.rest[0];
    if (sign === '+' || sign === '-') {
        cursor.at += 1;
        const hours = cursor.number(2, 0, 25);
        const minutes = cursor.number(2, 0, 59);
        return (sign === '-' ? -1 : 1) * (hours * 60 + minutes);
    }
    const name = lower(/^[^ \t\n\f\r]{0,5}/.exec(cursor.rest)?.[0] ?? '');
    cursor.at += name.length;
    if (Object.hasOwn(ZONES, name)) {
        return (ZONES[name] ?? 0) * 60;
    }
    // A military zone, or any other name of letters, is read as UTC, as RFC 2822 asks.
    if (/^(?:[a-ik-z]|[a-z]{3,})$/.test(name)) {
        return 0;
    }
    throw new RangeError();
}

/** Passes over a comment, in parentheses that may nest, and the space after it. */
function comment(cursor: Cursor): void {
    if (!cursor.rest.startsWith('(')) {
        return;
    }
    cursor.at += 1;
    let depth = 1;
    let escaped = false;
    for (const character of cursor.rest) {
        cursor.at += character.length;
        if (escaped) {
            escaped = false;
        } else if (character === '\\') {
            escaped = true;
        } else if (character === ')') {
            depth -= 1;
            if (depth === 0) {
                break;
            }
        } else if (character === '(') {
            depth += 1;
        }
    }
    if (depth > 0) {
        throw new RangeError();
    }
    cursor.space();
}

const HTTP_WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/**
 * The moment the HTTP date `text` names (RFC 9110), as `Date` and `Retry-After` write it, in
 * milliseconds since 1970: read as RFC 2822 reads it, with a weekday HTTP spells, which is not held
 * against the date.
 */
export function httpDate(text: string): number | undefined {
    const trimmed = text.replace(/^[ \t]+|[ \t]+$/g, '');
    if (trimmed.length > 64) {
        return undefined;
    }
    const comma = trimmed.indexOf(',');
    const weekday = trimmed.slice(0, comma);
    const date = trimmed.slice(comma + 1);
    if (comma >= 0 && (!HTTP_WEEKDAYS.includes(weekday) || date.includes(','))) {
        return undefined;
    }
    return rfc2822((comma < 0 ? trimmed : date).replace(/^[ \t]+/, ''));
}

/** `at` as HTTP writes a date: `Fri, 15 Jan 2027 08:00:00 GMT`. */
export function written(at: Date): string {
    return at.toUTCString();
}
