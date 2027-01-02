// What HTML's text and its attributes' values say: each character reference read as a browser
// reads one, and each line's end made `\n`, as the `xml` crate reads them.
//
// Unlike XML, HTML refuses no reference: one it does not know is text, a name it knows may be
// written without its `;`, and a number names some character whatever it is. Nothing here fails,
// and nothing a reference says is longer than two characters.

import { windows1252 } from '@nightworksio/lunarlight-lines';

import { legacyAt, namedCharacters } from './entities.ts';

/** The character that stands for one a number cannot name. */
const REPLACEMENT = '\uFFFD';

/** The last character Unicode has. A number past it stays past it, however long it is. */
const LAST = 0x10ffff;

/** An ASCII letter or digit. */
const ALPHANUMERIC = /[0-9A-Za-z]/u;

/** Anything but an ASCII letter or digit, which ends a name. */
const NOT_ALPHANUMERIC = /[^0-9A-Za-z]/u;

/**
 * What the reference `rest` starts with says, after its `&`, and how many characters of `rest` it
 * is written in, its `&` and any `;` included; nothing where the `&` is only itself. In an
 * attribute's value, a name written without its `;` and followed by `=` or a letter or digit is
 * text, so that a query string such as `?a=1&copy=2` means what it says.
 */
function reference(rest: string, attribute?: boolean): readonly [number, string] | undefined {
    const body = rest.slice(1);
    if (body.startsWith('#')) {
        return numbered(body.slice(1));
    }
    // A name runs to the first character that is no letter or digit, or to the end, which is at
    // -1 and closes no name. A run is read once however long it is, and no `&` is in one, so a
    // page's references cost one pass over it.
    const run = body.search(NOT_ALPHANUMERIC);
    const said = body.charAt(run) === ';' ? namedCharacters(body.slice(0, run)) : undefined;
    if (said !== undefined) {
        return [run + 2, said];
    }
    // A name written without its `;` is read as the longest of the few that may be, so `&notit;`
    // is `¬` and `it;`.
    const legacy = legacyAt(body);
    if (legacy === undefined) {
        return undefined;
    }
    const [name, stands] = legacy;
    const next = body.charAt(name.length);
    if (attribute === true && (next === '=' || ALPHANUMERIC.test(next))) {
        return undefined;
    }
    return [name.length + 1, stands];
}

/**
 * The reference `&#` followed by `number`: decimal, or hexadecimal after `x` or `X`, with or
 * without its `;`. With no digit, it is text.
 */
function numbered(number: string): readonly [number, string] | undefined {
    const hex = number.startsWith('x') || number.startsWith('X');
    const digits = hex ? number.slice(1) : number;
    const radix = hex ? 16 : 10;
    let count = 0;
    let value = 0;
    for (;;) {
        const digit = Number.parseInt(digits.charAt(count), radix);
        if (Number.isNaN(digit)) {
            break;
        }
        value = Math.min(value * radix + digit, LAST + 1);
        count += 1;
    }
    if (count === 0) {
        return undefined;
    }
    const closed = digits.charAt(count) === ';' ? 1 : 0;
    return [(hex ? 3 : 2) + count + closed, character(value)];
}

/**
 * The character a number stands for. From 128 to 159 it is the character of Windows-1252, which is
 * what a page that writes `&#150;` means, and a number Windows-1252 leaves undefined stands for
 * itself. Zero, a surrogate and a number past the last character stand for U+FFFD, the
 * replacement character.
 */
function character(value: number): string {
    if (value >= 0x80 && value <= 0x9f) {
        return windows1252(value);
    }
    if (value === 0 || (value >= 0xd800 && value <= 0xdfff) || value > LAST) {
        return REPLACEMENT;
    }
    return String.fromCodePoint(value);
}

/** HTML's space: tab, line feed, form feed, carriage return and space. */
const SPACE: ReadonlySet<string> = new Set(['\t', '\n', '\f', '\r', ' ']);

/**
 * Where in `raw`, text of HTML, the first character it says that is not space is written, or
 * nothing where it says only space. A reference counts as what it says, since WHATWG's tokenizer
 * gives the tree the characters a reference says and not how it is written: `&#10;` and `&Tab;` are
 * space as a line feed and a tab written as they are, and `&nbsp;` is not. No name says space and
 * then something else, so a reference is never cut in two. What is written before that character
 * is ASCII, so it is as many bytes as characters.
 */
export function firstSaid(raw: string): number | undefined {
    let at = 0;
    while (at < raw.length) {
        const read = raw.startsWith('&', at)
            ? reference(raw.slice(at))
            : ([1, raw.charAt(at)] as const);
        if (read === undefined || !SPACE.has(read[1])) {
            return at;
        }
        at += read[0];
    }
    return undefined;
}

/**
 * What `raw` says as text between tags in HTML, or as an attribute's value where `attribute` is
 * set: each reference read as a browser reads one there, and each line's end, `\r\n` or a lone
 * `\r`, made `\n`. A reference HTML does not know is text.
 */
export function unescape(raw: string, attribute = false): string {
    let said = '';
    // Where the text not yet said starts. What a reference or a line's end is written in holds no
    // `&` and no `\r`, so each is found past it.
    let at = 0;
    for (const { index } of raw.matchAll(/[&\r]/gu)) {
        said += raw.slice(at, index);
        if (raw.charAt(index) === '\r') {
            said += '\n';
            at = index + (raw.charAt(index + 1) === '\n' ? 2 : 1);
        } else {
            const [length, read] = reference(raw.slice(index), attribute) ?? [1, '&'];
            said += read;
            at = index + length;
        }
    }
    return said + raw.slice(at);
}
