// A media type, as RFC 6838 names one and RFC 9110 writes its parameters.

import { cut, lower } from '@nightworksio/lunarlight-shared';

import { ALNUM, Cursor, among } from './written.ts';

/**
 * The top-level types IANA registers. A media type is told from a relative path by its first part
 * being one of these, so `text/plain` is a media type and `src/main.rs` is a path.
 */
export const MIME_TYPES: readonly string[] = [
    'application',
    'audio',
    'example',
    'font',
    'haptics',
    'image',
    'message',
    'model',
    'multipart',
    'text',
    'video',
];

/** The most characters of a subtype, as RFC 6838 bounds a name. */
const MOST_SUBTYPE = 127;

/** What RFC 6838 takes in a name: letters, digits and these marks. */
const NAME_UNITS = `${ALNUM}!#$&-^_.+`;

/** What RFC 9110 takes in a token: letters, digits and these marks. */
const TOKEN_UNITS = `${ALNUM}!#$%&'*+-.^_\`|~`;

/** A space and a tab, the white space a header takes around a `;`. */
const BLANK = ' \t';

/**
 * Whether `text` is a media type: `type/subtype`, with any parameters after it,
 * `text/html; charset=utf-8`.
 *
 * The type is one of {@link MIME_TYPES} in any case, and either part may be the `*` of a range, as
 * `Accept` writes `image/*` and `*\/*`.
 */
export function isMime(text: string): boolean {
    const parts = cut(text, '/');
    if (parts === undefined) {
        return false;
    }
    const [type, rest] = parts;
    const known = MIME_TYPES.includes(lower(type));
    const cursor = new Cursor(rest);
    const subtype = cursor.eat('*') || (known && isName(cursor));
    return (type === '*' || known) && subtype && hasParameters(cursor);
}

/**
 * Passes over a subtype, and says whether one was there: a letter or a digit, then letters,
 * digits and the marks of a name.
 */
function isName(cursor: Cursor): boolean {
    const starts = among(ALNUM, cursor.peek());
    return cursor.eatWhile(NAME_UNITS) <= MOST_SUBTYPE && starts;
}

/**
 * Passes over every parameter to the end, `; name=value`, and says whether nothing else was
 * there.
 */
function hasParameters(cursor: Cursor): boolean {
    for (;;) {
        cursor.eatWhile(BLANK);
        if (cursor.done()) {
            return true;
        }
        if (!cursor.eat(';')) {
            return false;
        }
        cursor.eatWhile(BLANK);
        if (cursor.eatWhile(TOKEN_UNITS) === 0 || !cursor.eat('=') || !isValue(cursor)) {
            return false;
        }
    }
}

/**
 * Passes over a parameter's value, a token or a quoted string, and says whether one was there.
 */
function isValue(cursor: Cursor): boolean {
    if (!cursor.eat('"')) {
        return cursor.eatWhile(TOKEN_UNITS) > 0;
    }
    const closed = quoted(cursor.rest());
    cursor.pass(closed ?? 0);
    return closed !== undefined;
}

/**
 * How many code units of `text` a quoted string takes after the quote that opens it, the quote
 * that closes it among them, where one does.
 *
 * A backslash takes the character after it as itself, a quote among them. At the end of the text
 * it takes nothing, and the string is not closed.
 */
export function quoted(text: string): number | undefined {
    let escaped = false;
    let at = 0;
    for (const character of text) {
        at += character.length;
        if (escaped) {
            escaped = false;
        } else if (character === '\\') {
            escaped = true;
        } else if (character === '"') {
            return at;
        }
    }
    return undefined;
}
