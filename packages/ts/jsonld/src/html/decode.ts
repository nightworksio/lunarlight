// What HTML's text and its attributes' values say: each character reference read as a browser
// reads one, and each line's end made `\n`, as the `xml` crate reads them.
//
// Unlike XML, HTML refuses no reference: one it does not know is text, a name it knows may be
// written without its `;`, and a number names some character whatever it is. Nothing here fails,
// and nothing a reference says is longer than two characters.

import { windows1252 } from '@nightworksio/lunarlight-lines';

import { isLegacy, namedCharacters } from './entities.ts';

/** The longest name in the list, without its `;`. */
const LONGEST = 31;

/** The character that stands for one a number cannot name. */
const REPLACEMENT = '\uFFFD';

/** The last character Unicode has. A number past it stays past it, however long it is. */
const LAST = 0x10ffff;

/** One ASCII letter or digit. */
const ALPHANUMERIC = /^[0-9A-Za-z]$/u;

/**
 * What the reference `rest` starts with says, after its `&`, and how many characters of `rest` it
 * is written in, its `&` and any `;` included; nothing where the `&` is only itself. In an
 * attribute's value, a name written without its `;` and followed by `=` or a letter or digit is
 * text, so that a query string such as `?a=1&copy=2` means what it says.
 */
function reference(rest: string, attribute: boolean): readonly [number, string] | undefined {
    const body = rest.slice(1);
    if (body.startsWith('#')) {
        return numbered(body.slice(1));
    }
    // A name is looked for in no more letters than the longest has: past them no `;` can close
    // one, and each `&` costs a bounded step however long a run of letters follows it.
    let run = 0;
    while (run < LONGEST && ALPHANUMERIC.test(body.charAt(run))) {
        run += 1;
    }
    if (body.charAt(run) === ';') {
        const said = namedCharacters(body.slice(0, run));
        if (said !== undefined) {
            return [run + 2, said];
        }
    }
    // A name written without its `;` is read as the longest of the few that may be, so `&notit;`
    // is `¬` and `it;`.
    for (let length = run; length >= 1; length -= 1) {
        const name = body.slice(0, length);
        const said = isLegacy(name) ? namedCharacters(name) : undefined;
        if (said === undefined) {
            continue;
        }
        const next = body.charAt(length);
        if (attribute && (next === '=' || ALPHANUMERIC.test(next))) {
            return undefined;
        }
        return [length + 1, said];
    }
    return undefined;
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

/**
 * What `raw` says as text between tags in HTML, or as an attribute's value where `attribute` is
 * set: each reference read as a browser reads one there, and each line's end, `\r\n` or a lone
 * `\r`, made `\n`. A reference HTML does not know is text.
 */
export function unescape(raw: string, attribute = false): string {
    if (!raw.includes('&') && !raw.includes('\r')) {
        return raw;
    }
    let said = '';
    let at = 0;
    while (at < raw.length) {
        const written = raw.charAt(at);
        if (written === '\r') {
            said += '\n';
            at += raw.charAt(at + 1) === '\n' ? 2 : 1;
        } else if (written === '&') {
            const [length, read] = reference(raw.slice(at), attribute) ?? [1, '&'];
            said += read;
            at += length;
        } else {
            said += written;
            at += 1;
        }
    }
    return said;
}
