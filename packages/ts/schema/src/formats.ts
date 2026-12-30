/**
 * `format` as an assertion, for a caller that asks for the format-assertion vocabulary of JSON
 * Schema 2020-12, as the Rust crate's `Schema::asserting_formats` reads it.
 *
 * A schema reads `format` as a word about a value by default. {@link assertingFormats} gives the
 * same schema with `format` read as an assertion: a string of one of the {@link FORMATS} that is not
 * of it is off, by the keyword `format`, and a format of any other name stays a word. Each is read
 * as the RFC that section 7.3 of the validation specification names defines it, a moment by the
 * calendar package's grammar and a reference by the http package's. It is an entry of its own, as
 * what it reads, the tables of IDNA2008 among them, weighs more than the rest of the package.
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

import { isDate, isDateTime, isTime } from '@nightworksio/lunarlight-calendar';
import {
    isIri,
    isIriReference,
    isUri,
    isUriReference,
    isUriTemplate,
    uuidBytes,
} from '@nightworksio/lunarlight-http';
import { Limits, Pointer } from '@nightworksio/lunarlight-json';
import { iso8601Parts } from '@nightworksio/lunarlight-units';

import type { Schema } from './compile.ts';
import { email } from './format/email.ts';
import { hostname, idnHostname } from './format/idna.ts';
import { ipv4, ipv6 } from './format/ip.ts';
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
            return isDateTime(text);
        case 'date':
            return isDate(text);
        case 'time':
            return isTime(text);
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
            return isUri(text);
        case 'uri-reference':
            return isUriReference(text);
        case 'iri':
            return isIri(text);
        case 'iri-reference':
            return isIriReference(text);
        case 'uuid':
            return uuidBytes(text) !== undefined;
        case 'uri-template':
            return isUriTemplate(text);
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
 * `duration`, by the grammar of RFC 3339's appendix A: `P`, then weeks alone, or years, months and
 * days in that order, and a `T` with hours, minutes and seconds in the same way. Its letters are in
 * either case, as ABNF reads a quoted letter, and ASCII's alone. The units package walks the parts;
 * a number here is digits alone, with no fraction.
 */
function duration(text: string): boolean {
    const parts = iso8601Parts(text);
    if (parts === undefined || parts.some((part) => part.fraction !== undefined)) {
        return false;
    }
    const letters = (timed: boolean): string =>
        parts
            .filter((part) => part.timed === timed)
            .map((part) => part.letter)
            .join('');
    const date = letters(false);
    const time = letters(true);
    const timed = time !== '';
    if (timed && !'HMS'.includes(time)) {
        return false;
    }
    if (date === 'W') {
        return !timed;
    }
    return date === '' ? timed : 'YMD'.includes(date);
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
