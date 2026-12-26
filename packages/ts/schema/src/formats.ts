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

import { upper } from '@nightworksio/lunarlight-bytes';
import { daysIn } from '@nightworksio/lunarlight-calendar';
import { uuidBytes } from '@nightworksio/lunarlight-http';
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
            return dateTimeIn(text);
        case 'date':
            return dateIn(text);
        case 'time':
            return timeIn(text);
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

/**
 * Whether `text` is a `date-time`: a moment as RFC 3339 writes one, a full date, `T` in either case,
 * and a full time with its offset, a leap second taken where UTC adds one. It is the format of that
 * name, for a reader of a value that has no schema.
 */
export function isDateTime(text: string): boolean {
    return dateTimeIn(text);
}

/**
 * Whether `text` is a `uri`: a reference with a scheme, each part of it in the grammar of RFC 3986.
 * It is the format of that name, for a reader of a value that has no schema.
 */
export function isUri(text: string): boolean {
    return reference(text, 'uri');
}

/**
 * Whether `text` is a `uri-reference`: a URI, or a reference relative to one, the empty text among
 * them, by the grammar of RFC 3986. It is the format of that name, for a reader of a value that has
 * no schema.
 */
export function isUriReference(text: string): boolean {
    return reference(text, 'uri-reference');
}

/** RFC 3339's `full-date`: a year, a month and a day, each of ASCII's digits alone. */
const DATES = /^(\d{4})-(\d{2})-(\d{2})$/u;

/**
 * RFC 3339's `full-time`: an hour, a minute and a second, a fraction where one is written, and the
 * offset from UTC, `Z` or a sign, hours and minutes. Its letters are in either case.
 */
const TIMES = /^(\d{2}):(\d{2}):(\d{2})(?:\.\d+)?(?:[Zz]|([+-])(\d{2}):(\d{2}))$/u;

/** Whether `text` is a `full-date` of a day there is. */
function dateIn(text: string): boolean {
    return matched(DATES.exec(text), dayOf);
}

/** Whether `text` is a `full-time` of a time there is. */
function timeIn(text: string): boolean {
    return matched(TIMES.exec(text), timeOf);
}

/**
 * Whether `text` is a `date-time`: a `full-date`, which is ten characters long, a `T` in either
 * case, and a `full-time`.
 */
function dateTimeIn(text: string): boolean {
    return 'Tt'.includes(text.charAt(10)) && dateIn(text.slice(0, 10)) && timeIn(text.slice(11));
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

/**
 * `duration`, by the grammar of RFC 3339's appendix A: `P`, then weeks alone, or years, months and
 * days in that order, and a `T` with hours, minutes and seconds in the same way. Its letters are in
 * either case, as ABNF reads a quoted letter, and ASCII's alone.
 */
function duration(text: string): boolean {
    const written = upper(text);
    if (!written.startsWith('P')) {
        return false;
    }
    const rest = written.slice(1);
    const at = rest.indexOf('T');
    const timed = at >= 0;
    const date = units(timed ? rest.slice(0, at) : rest);
    if (date === undefined) {
        return false;
    }
    if (timed) {
        const time = units(rest.slice(at + 1));
        if (time === undefined || time === '' || !'HMS'.includes(time)) {
            return false;
        }
    }
    if (date === 'W') {
        return !timed;
    }
    return date === '' ? timed : 'YMD'.includes(date);
}

/** The letters of `part`, a run of numbers each with a letter after it, or nothing. */
function units(part: string): string | undefined {
    let letters = '';
    let digits = 0;
    for (const character of part) {
        if (character >= '0' && character <= '9') {
            digits += 1;
        } else if ('YMWDHS'.includes(character) && digits > 0) {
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
