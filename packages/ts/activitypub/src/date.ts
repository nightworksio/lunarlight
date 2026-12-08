// A request's `Date`, read as RFC 2822 writes one and as the signature's reader (jiff's) reads it,
// which holds a weekday against its date, and written as HTTP writes one.

import { lower } from '@nightworksio/lunarlight-bytes';

const WEEKDAYS = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const ZONES: ReadonlyMap<string, number> = new Map([
    ['ut', 0],
    ['gmt', 0],
    ['z', 0],
    ['est', -5],
    ['edt', -4],
    ['cst', -6],
    ['cdt', -5],
    ['mst', -7],
    ['mdt', -6],
    ['pst', -8],
    ['pdt', -7],
]);

/** Ends the reading of a text that is no date, which {@link rfc2822} answers with nothing. */
function refuse(): never {
    // Stryker disable next-line StringLiteral: the error is caught where the date is read, and its words are read by no one.
    throw new RangeError('not a date as RFC 2822 writes one');
}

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
            refuse();
        }
    }

    /** The number the next `count` characters write, from `least` to `most`. */
    number(count: number, least: number, most: number): number {
        const digits = this.rest.slice(0, count);
        this.at += count;
        const value = Number(digits);
        if (!new RegExp(String.raw`^\d{${count}}$`).test(digits) || value < least || value > most) {
            refuse();
        }
        return value;
    }

    /** Which of `names` the next three letters are, in any case. */
    name(names: readonly string[]): number {
        const found = names.indexOf(lower(this.rest.slice(0, 3)));
        if (found < 0 || !/^[a-zA-Z]{3}/.test(this.rest)) {
            refuse();
        }
        this.at += 3;
        return found;
    }

    expect(character: string): void {
        if (!this.rest.startsWith(character)) {
            refuse();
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
        refuse();
    }
    cursor.space();
    const weekday = weekdayOf(cursor);
    const day = cursor.number(/^\d\d/.test(cursor.rest) ? 2 : 1, 1, 31);
    cursor.needSpace();
    if (cursor.rest.length < 3) {
        refuse();
    }
    const month = cursor.name(MONTHS);
    cursor.needSpace();
    // The digits written, as far as four: up to the first character that is none, or the end.
    const digits = Math.min(cursor.rest.search(/\D|$/), 4);
    if (digits < 2) {
        refuse();
    }
    const year = yearOf(cursor.number(digits, 0, 9999), digits);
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
        refuse();
    }
    const date = new Date(0);
    date.setUTCFullYear(year, month, day);
    date.setUTCHours(hour, minute, second, 0);
    if (date.getUTCDate() !== day || (weekday !== undefined && date.getUTCDay() !== weekday)) {
        refuse();
    }
    const offset = zone(cursor);
    cursor.space();
    comment(cursor);
    if (cursor.rest !== '') {
        refuse();
    }
    return date.getTime() - offset * 60_000;
}

/** The weekday written before the date, followed by a comma, where one is written. */
function weekdayOf(cursor: Cursor): number | undefined {
    if (/^\d/.test(cursor.rest)) {
        return undefined;
    }
    if (cursor.rest.length < 4) {
        refuse();
    }
    const weekday = cursor.name(WEEKDAYS);
    cursor.space();
    cursor.expect(',');
    cursor.space();
    return weekday;
}

/** The year `written` names in `digits` digits: two are 2000 to 2049 or 1950 to 1999. */
function yearOf(written: number, digits: number): number {
    if (digits === 4) {
        return written;
    }
    return digits === 2 && written <= 49 ? written + 2000 : written + 1900;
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
    // At most five characters, up to the first white space.
    const name = lower(cursor.rest.slice(0, 5).replace(/[ \t\n\f\r][^]*/, ''));
    cursor.at += name.length;
    const hours = ZONES.get(name);
    if (hours !== undefined) {
        return hours * 60;
    }
    // A military zone, or any other name of letters, is read as UTC, as RFC 2822 asks.
    if (/^(?:[a-ik-z]|[a-z]{3,})$/.test(name)) {
        return 0;
    }
    refuse();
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
        refuse();
    }
    cursor.space();
}

/** `at` as HTTP writes a date: `Fri, 15 Jan 2027 08:00:00 GMT`. */
export function written(at: Date): string {
    return at.toUTCString();
}
