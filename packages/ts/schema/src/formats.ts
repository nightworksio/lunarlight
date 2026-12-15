/**
 * `format` as an assertion, for a caller that asks for the format-assertion vocabulary of JSON
 * Schema 2020-12, as the Rust crate's `Schema::asserting_formats` reads it.
 *
 * A schema reads `format` as a word about a value by default. {@link assertingFormats} gives the
 * same schema with `format` read as an assertion: a string of one of the {@link FORMATS} that is not
 * of it is off, by the keyword `format`, and a format of any other name stays a word. Each is read
 * as the RFC that section 7.3 of the validation specification names defines it. It is an entry of
 * its own, as what it reads, the tables of IDNA2008 among them, weighs more than the rest of the
 * package.
 *
 * ```ts
 * import { Schema } from '@nightworksio/lunarlight-schema';
 * import { assertingFormats } from '@nightworksio/lunarlight-schema/formats';
 *
 * const schema = assertingFormats(Schema.read('{"format": "date-time"}'));
 * schema.check('"yesterday"')?.keyword; // 'format'
 * ```
 *
 * @module
 */

import { uuidBytes } from '@nightworksio/lunarlight-bytes';
import { daysIn } from '@nightworksio/lunarlight-calendar';
import { Limits, Pointer } from '@nightworksio/lunarlight-json';

import type { Schema } from './compile.ts';
import { email } from './format/email.ts';
import { hostname, idnHostname } from './format/idna.ts';
import { ipv4, ipv6, reference, template } from './format/uri.ts';
import { Regex } from './regex.ts';

/**
 * Every format asserted, in the order section 7.3 of JSON Schema's validation specification lists
 * them. A format of another name asserts nothing, asserted or not.
 */
export const FORMATS: readonly string[] = [
    'date-time',
    'date',
    'time',
    'duration',
    'email',
    'idn-email',
    'hostname',
    'idn-hostname',
    'ipv4',
    'ipv6',
    'uri',
    'uri-reference',
    'iri',
    'iri-reference',
    'uuid',
    'uri-template',
    'json-pointer',
    'relative-json-pointer',
    'regex',
];

/** The same schema, with `format` read as an assertion. */
export function assertingFormats(schema: Schema): Schema {
    return schema.asserting(holds);
}

/**
 * Whether `text` is of `format`, or `undefined` where `format` is none of {@link FORMATS}. A `regex`
 * compiles to at most `pattern` instructions, as a `pattern` does.
 */
export function holds(format: string, text: string, pattern: number): boolean | undefined {
    switch (format) {
        case 'date-time':
            return whole(text, (cursor) => cursor.date() && cursor.eat('T') && cursor.time());
        case 'date':
            return whole(text, (cursor) => cursor.date());
        case 'time':
            return whole(text, (cursor) => cursor.time());
        case 'duration':
            return duration(text);
        case 'email':
            return email(text, false);
        case 'idn-email':
            return email(text, true);
        case 'hostname':
            return hostname(text);
        case 'idn-hostname':
            return idnHostname(text);
        case 'ipv4':
            return ipv4(text);
        case 'ipv6':
            return ipv6(text);
        case 'uri':
        case 'uri-reference':
        case 'iri':
        case 'iri-reference':
            return reference(text, format);
        case 'uuid':
            return uuidBytes(text) !== undefined;
        case 'uri-template':
            return template(text);
        case 'json-pointer':
            return jsonPointer(text);
        case 'relative-json-pointer':
            return relativeJsonPointer(text);
        case 'regex':
            return Regex.compile(text, pattern) instanceof Regex;
        default:
            return undefined;
    }
}

/** Whether `read` reads the whole of `text`. */
function whole(text: string, read: (cursor: Cursor) => boolean): boolean {
    const cursor = new Cursor(text);
    return read(cursor) && cursor.done();
}

/** A text read a character at a time, by the grammar of RFC 3339's dates and times. */
class Cursor {
    readonly #text: string;
    #at = 0;

    constructor(text: string) {
        this.#text = text;
    }

    /** Whether all of it is read. */
    done(): boolean {
        return this.#at === this.#text.length;
    }

    /** The next character, read where it is `character`, or its ASCII letter in lower case. */
    eat(character: string): boolean {
        const next = this.#text[this.#at];
        if (next !== character && next !== character.toLowerCase()) {
            return false;
        }
        this.#at += 1;
        return true;
    }

    /** The number the next `count` digits write, of ASCII's digits alone, or -1. */
    number(count: number): number {
        const digits = this.#text.slice(this.#at, this.#at + count);
        if (!/^\d+$/u.test(digits) || digits.length !== count) {
            return -1;
        }
        this.#at += count;
        return Number(digits);
    }

    /** `full-date`: a year, a month and a day of that month. */
    date(): boolean {
        const year = this.number(4);
        const month = this.eat('-') ? this.number(2) : -1;
        const day = this.eat('-') ? this.number(2) : -1;
        return year >= 0 && day >= 1 && day <= daysIn(year, month);
    }

    /**
     * `full-time`: an hour, a minute and a second, its fraction, and its offset from UTC. A second of
     * 60 is a leap second, which UTC adds after 23:59:59 alone, so it is taken where the time less
     * its offset is 23:59.
     */
    time(): boolean {
        const hour = this.number(2);
        const minute = this.eat(':') ? this.number(2) : -1;
        const second = this.eat(':') ? this.number(2) : -1;
        if (hour < 0 || hour > 23 || minute < 0 || minute > 59 || second < 0 || second > 60) {
            return false;
        }
        if (!this.fraction()) {
            return false;
        }
        const offset = this.offset();
        if (offset === undefined) {
            return false;
        }
        const day = 24 * 60;
        return (
            second !== 60 || (((hour * 60 + minute - offset) % day) + day) % day === 23 * 60 + 59
        );
    }

    /** A second's fraction, where one is written: a `.` and at least one digit. */
    fraction(): boolean {
        if (!this.eat('.')) {
            return true;
        }
        if (this.number(1) < 0) {
            return false;
        }
        while (this.number(1) >= 0) {
            // Every digit of the fraction is read.
        }
        return true;
    }

    /** The offset from UTC in minutes, `Z` or a sign, hours and minutes, or `undefined`. */
    offset(): number | undefined {
        if (this.eat('Z')) {
            return 0;
        }
        const sign = this.#text[this.#at];
        if (sign !== '+' && sign !== '-') {
            return undefined;
        }
        this.#at += 1;
        const hours = this.number(2);
        const minutes = this.eat(':') ? this.number(2) : -1;
        if (hours < 0 || hours > 23 || minutes < 0 || minutes > 59) {
            return undefined;
        }
        return (sign === '+' ? 1 : -1) * (hours * 60 + minutes);
    }
}

/**
 * `duration`, by the grammar of RFC 3339's appendix A: `P`, then weeks alone, or years, months and
 * days in that order, and a `T` with hours, minutes and seconds in the same way. Its letters are in
 * either case, as ABNF reads a quoted letter, and ASCII's alone.
 */
function duration(text: string): boolean {
    const upper = text.replaceAll(/[a-z]/gu, (letter) => letter.toUpperCase());
    if (!upper.startsWith('P')) {
        return false;
    }
    const rest = upper.slice(1);
    const at = rest.indexOf('T');
    const date = units(at < 0 ? rest : rest.slice(0, at));
    const time = at < 0 ? '' : units(rest.slice(at + 1));
    if (
        date === undefined ||
        time === undefined ||
        (at >= 0 && (time === '' || !'HMS'.includes(time)))
    ) {
        return false;
    }
    if (date === 'W') {
        return at < 0;
    }
    return date === '' ? at >= 0 : 'YMD'.includes(date);
}

/** The letters of `part`, a run of numbers each with a letter after it, or nothing. */
function units(part: string): string | undefined {
    let letters = '';
    let digits = 0;
    for (const character of part) {
        if (character >= '0' && character <= '9') {
            digits += 1;
        } else if (character >= 'A' && character <= 'Z' && digits > 0) {
            letters += character;
            digits = 0;
        } else {
            return undefined;
        }
    }
    return digits === 0 ? letters : undefined;
}

/** `json-pointer`: empty, or each token after a `/`, as `json` reads one, however long or deep. */
function jsonPointer(text: string): boolean {
    try {
        Pointer.parse(text, new Limits(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER));
        return true;
    } catch {
        return false;
    }
}

/**
 * `relative-json-pointer`: a number of levels up, in decimal without a leading zero, an index moved
 * by `+` or `-` and a number where one is written, and then `#` or a JSON Pointer.
 */
function relativeJsonPointer(text: string): boolean {
    const read = /^(?:0|[1-9]\d*)(?:[+-][1-9]\d*)?/u.exec(text);
    if (read === null) {
        return false;
    }
    const rest = text.slice(read[0].length);
    return rest === '#' || jsonPointer(rest);
}
