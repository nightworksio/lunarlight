// A media type read from a `Content-Type` as RFC 9110 writes it (section 8.3.1), as the Rust crate's
// `MediaType` reads it, and the ones a service and its client agree on, by name.

import { longerThan, lower, trimmedEnd } from '@nightworksio/lunarlight-shared';

import { isToken, parameterIn, quotedAt, tokenAt } from './field.ts';

/** The media type of a JSON body, asked for or answered. */
export const JSON_TYPE = 'application/json';
/** The media type of a refusal written as a problem document (RFC 9457). */
export const PROBLEM_TYPE = 'application/problem+json';
/** The media type of a form's fields, as a browser sends them. */
export const FORM_TYPE = 'application/x-www-form-urlencoded';
/** The media type of bytes that say nothing of what they are. */
export const OCTET_STREAM_TYPE = 'application/octet-stream';
/** The media type of an XML document that names no vendor. */
export const XML_TYPE = 'application/xml';
/** The media type of plain text. */
export const TEXT_TYPE = 'text/plain';
/** The media type of a web page. */
export const HTML_TYPE = 'text/html';

/**
 * A media type, such as `application/vnd.api+json; charset=utf-8`: a type and a subtype, each a
 * token, and parameters, each a name and a token or a quoted string.
 *
 * What a caller asks of a media type is nearly always what it is beneath its parameters, and
 * whether it is JSON or XML whatever vendor's name it goes by: RFC 6839 names the `+json` and
 * `+xml` suffixes so that a reader can tell. The type, the subtype and a parameter's name carry no
 * case, so each is held in lower case; a parameter's value is kept as written.
 */
export class MediaType {
    /** The most bytes of a media type that are read, its parameters among them. */
    static readonly MOST_BYTES = 1024;
    /** The most bytes of a type or a subtype (RFC 6838, section 4.2). */
    static readonly MOST_NAME_BYTES = 127;
    /** The most parameters read on one media type. */
    static readonly MOST_PARAMETERS = 16;

    readonly #type: string;
    readonly #subtype: string;
    readonly #parameters: readonly (readonly [string, string])[];

    private constructor(
        type: string,
        subtype: string,
        parameters: readonly (readonly [string, string])[],
    ) {
        this.#type = type;
        this.#subtype = subtype;
        this.#parameters = parameters;
    }

    /**
     * `text` read as a media type, as a `Content-Type` writes one, with space around it read past;
     * nothing where it is not one: longer than {@link MediaType.MOST_BYTES}, a type or a subtype
     * longer than {@link MediaType.MOST_NAME_BYTES}, more than {@link MediaType.MOST_PARAMETERS}
     * parameters, or not wholly in the grammar. An empty parameter, as a `;` at the end writes one,
     * is read past.
     */
    static parse(text: string): MediaType | undefined {
        return MediaType.read(text, 'strict');
    }

    /**
     * `text` read as a media type as `reading` says, strictly as {@link MediaType.parse} reads it
     * or leniently, within the same bounds; nothing where it is not one.
     */
    static read(text: string, reading: MediaReading): MediaType | undefined {
        const lenient = reading === 'lenient';
        // A text is never longer in UTF-16 code units than in bytes, so the first test spares the
        // second for a long one.
        if (longerThan(text, MediaType.MOST_BYTES)) {
            return undefined;
        }
        let at = space(text, 0);
        const type = name(text, at);
        if (type === undefined || text[type[1]] !== '/') {
            return undefined;
        }
        const subtype = name(text, type[1] + 1);
        if (subtype === undefined) {
            return undefined;
        }
        at = subtype[1];
        const parameters: (readonly [string, string])[] = [];
        for (;;) {
            at = space(text, at);
            if (at === text.length) {
                return new MediaType(type[0], subtype[0], parameters);
            }
            if (text[at] !== ';') {
                return undefined;
            }
            at = space(text, at + 1);
            if (at === text.length || text[at] === ';') {
                continue;
            }
            if (parameters.length === MediaType.MOST_PARAMETERS) {
                return undefined;
            }
            const end = parameterAt(text, at, lenient, parameters);
            if (end === undefined) {
                return undefined;
            }
            at = end;
        }
    }

    /** What the media type is beneath its parameters, its base value: type and subtype, in lower case. */
    essence(): string {
        return `${this.#type}/${this.#subtype}`;
    }

    /** The type, such as `application` or `text`. */
    type(): string {
        return this.#type;
    }

    /** The subtype, such as `vnd.api+json`. */
    subtype(): string {
        return this.#subtype;
    }

    /** What follows the subtype's last `+`, such as `json` or `xml`; nothing where nothing does. */
    suffix(): string | undefined {
        const plus = this.#subtype.lastIndexOf('+');
        const suffix = plus < 0 ? '' : this.#subtype.slice(plus + 1);
        return suffix === '' ? undefined : suffix;
    }

    /** Whether the body is JSON: `application/json`, or any type with the `+json` suffix. */
    isJson(): boolean {
        return this.essence() === JSON_TYPE || this.suffix() === 'json';
    }

    /** Whether the body is XML: `application/xml` or `text/xml`, or any type with the `+xml` suffix. */
    isXml(): boolean {
        return [XML_TYPE, 'text/xml'].includes(this.essence()) || this.suffix() === 'xml';
    }

    /** The value of the parameter `name`, whatever its case, as the first that names it writes it. */
    parameter(name: string): string | undefined {
        return parameterIn(this.#parameters, name);
    }

    /**
     * Every parameter, in the order written, each name in lower case: a frozen copy, so that what a
     * caller does with it changes nothing the media type writes.
     */
    parameters(): readonly (readonly [string, string])[] {
        return Object.freeze(
            this.#parameters.map(([name, value]) => Object.freeze([name, value] as const)),
        );
    }

    /** The media type as a `Content-Type` writes it, each value quoted where it is no token. */
    written(): string {
        return this.#parameters.reduce(
            (written, [name, value]) => `${written}; ${name}=${parameterValue(value)}`,
            this.essence(),
        );
    }
}

/**
 * Reads the parameter at `at` of `text` into `parameters`, its name in lower case, as `lenient`
 * says, and answers where it ends; a lenient reading passes over a name with no `=`. Nothing where
 * no parameter is there.
 */
function parameterAt(
    text: string,
    at: number,
    lenient: boolean,
    parameters: (readonly [string, string])[],
): number | undefined {
    const named = tokenAt(text, at);
    if (named === undefined) {
        return undefined;
    }
    const after = lenient ? space(text, named[1]) : named[1];
    if (lenient && (after === text.length || text[after] === ';')) {
        return after;
    }
    if (text[after] !== '=') {
        return undefined;
    }
    const value = valueAt(text, lenient ? space(text, after + 1) : after + 1, lenient);
    if (value === undefined) {
        return undefined;
    }
    parameters.push([lower(named[0]), value[0]]);
    return value[1];
}

/** The value at `at` of `text`: quoted, a token, or, read leniently, what runs to the next `;`. */
function valueAt(
    text: string,
    at: number,
    lenient: boolean,
): readonly [string, number] | undefined {
    if (text[at] === '"') {
        return quotedAt(text, at + 1);
    }
    return lenient ? loose(text, at) : tokenAt(text, at);
}

/** `value` as a parameter writes it: a token as it is, anything else quoted, `"` and `\` escaped. */
function parameterValue(value: string): string {
    if (isToken(value)) {
        return value;
    }
    const escaped = value.replace(/["\\]/g, String.raw`\$&`);
    return `"${escaped}"`;
}

/**
 * How a media type from elsewhere is read, as the Rust crate's `MediaReading` says it: `strict`, as
 * RFC 9110 writes one, or `lenient`, which also takes a parameter with no `=`, space around an `=`,
 * and an unquoted value that runs to the next `;` in printable ASCII but `"`, as some servers write
 * them. The type and the subtype are still tokens, a quoted string is still whole, and the bounds
 * are the same.
 */
export type MediaReading = 'strict' | 'lenient';

/**
 * An unquoted value read leniently from `at` of `text`, and where it ends: up to the next `;`,
 * without the space at its end, where every character is printable ASCII, a space or a tab and none
 * is a `"`, which would start a string it does not close.
 */
function loose(text: string, at: number): readonly [string, number] | undefined {
    const semicolon = text.indexOf(';', at);
    const end = semicolon === -1 ? text.length : semicolon;
    const value = trimmedEnd(text.slice(at, end), ' \t');
    return /^[\t !#-~]*$/.test(value) ? [value, end] : undefined;
}

/** Where the space and tabs from `at` of `text` end. */
function space(text: string, at: number): number {
    let end = at;
    while (text[end] === ' ' || text[end] === '\t') {
        end++;
    }
    return end;
}

/** A type or a subtype at `at` of `text`, in lower case: a token of at most 127 bytes. */
function name(text: string, at: number): readonly [string, number] | undefined {
    const found = tokenAt(text, at);
    return found === undefined || found[0].length > MediaType.MOST_NAME_BYTES
        ? undefined
        : [lower(found[0]), found[1]];
}
