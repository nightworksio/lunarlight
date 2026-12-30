// Text as RFC 5545 escapes it in a value and RFC 6868 in a parameter, and a content line as it
// folds one.
//
// A value ends at the end of its line, so a line break in a text, written as it is, ends the value
// and starts a line the text chose: a title typed as `x\r\nATTENDEE:mailto:someone` invites
// someone. RFC 5545 writes a line break in a text as `\n`, and `,` and `;`, which separate the
// parts of some values, as `\,` and `\;`; RFC 6868 writes one in a parameter as `^n`. Every other
// control character but the tab is no part of a text RFC 5545 reads, so it is left out rather than
// written for a reader to trip on.

import { widthOf } from '@nightworksio/lunarlight-shared';

/** The most octets of UTF-8 a written line holds, its line end not counted, as RFC 5545 asks. */
export const MOST_LINE_OCTETS = 75;

/** A control character RFC 5545 allows in no line: any but the tab. */
const CONTROL = /[\x00-\x08\x0A-\x1F\x7F]/u;

/** Whether `text` holds a control character RFC 5545 allows in no line: any but the tab. */
export function controlled(text: string): boolean {
    return CONTROL.test(text);
}

/** Every control character RFC 5545 allows nowhere but the line breaks, which are each written as one. */
const CONTROLS = /[\x00-\x08\x0B\x0C\x0E-\x1F\x7F]/gu;

/** Each line break: `\r\n`, `\r` or `\n`. */
const BREAKS = /\r\n|\r/gu;

/**
 * `text` with each line break, `\r\n`, `\r` or `\n`, as one `\n`, and then every other control
 * character but the tab left out. The breaks are read first, as the crate reads them: a `\r` is
 * one break with the `\n` straight after it alone, so `\r`, a NUL and `\n` are two.
 */
export function lineBroken(text: string): string {
    return text.replace(BREAKS, '\n').replace(CONTROLS, '');
}

/**
 * `text` as a TEXT value is written: `\` as `\\`, `;` as `\;`, `,` as `\,`, each line break,
 * `\r\n`, `\r` or `\n`, as `\n`, and every other control character but the tab left out.
 */
export function escaped(text: string): string {
    // Each is a backslash before the character, a line break before an `n`.
    return lineBroken(text).replace(
        /[\\;,\n]/gu,
        (character) => `\\${character === '\n' ? 'n' : character}`,
    );
}

/**
 * The text a TEXT value says: `\\`, `\;`, `\,`, and `\n` or `\N` as a line break. `\:` is a colon,
 * as writers that escape one mean it and as other readers take it. A backslash before anything
 * else, or at the end, is kept as it is written, as RFC 5545 gives it no other meaning.
 */
export function unescaped(value: string): string {
    // A backslash at the end has nothing after it to match, and is left as it is.
    return value.replace(/\\(.)/gsu, (whole, next: string) => {
        switch (next) {
            case '\\':
            case ';':
            case ',':
            case ':':
                return next;
            case 'n':
            case 'N':
                return '\n';
            default:
                return whole;
        }
    });
}

/** The texts a list of TEXT values says, cut at each `,` no backslash escapes, each unescaped. */
export function unescapedList(value: string): string[] {
    const parts: string[] = [];
    let start = 0;
    let escaping = false;
    // By UTF-16 unit, as `slice` counts: a `\` and a `,` are each one.
    for (const [at, unit] of value.split('').entries()) {
        if (escaping) {
            escaping = false;
        } else if (unit === '\\') {
            escaping = true;
        } else if (unit === ',') {
            parts.push(value.slice(start, at));
            start = at + 1;
        }
    }
    parts.push(value.slice(start));
    return parts.map(unescaped);
}

/**
 * `line` folded as RFC 5545 folds a content line: broken before the character that would take a
 * piece past {@link MOST_LINE_OCTETS} octets of UTF-8, each break a `\r\n` and a space, which
 * counts toward the piece it starts. A character is never cut in two.
 */
export function fold(line: string): string {
    let folded = '';
    let held = 0;
    for (const character of line) {
        const size = widthOf(Number(character.codePointAt(0)));
        if (held + size > MOST_LINE_OCTETS) {
            folded += '\r\n ';
            held = 1;
        }
        folded += character;
        held += size;
    }
    return folded;
}

/**
 * `value` as a parameter's value is written: each line break as `^n`, `"` as `^'` and `^` as `^^`,
 * as RFC 6868 writes them, every other control character but the tab left out, and the whole quoted
 * where it holds `;`, `:` or `,`.
 */
export function paramWritten(value: string): string {
    // Each is a caret before a mark: `n` for a line break, `'` for a quote, and the caret itself,
    // which is doubled first, so that no caret written for another is doubled.
    const written = lineBroken(value)
        .replaceAll('^', '^^')
        .replaceAll('"', "^'")
        .replaceAll('\n', '^n');
    return /[;:,]/u.test(written) ? `"${written}"` : written;
}

/**
 * The text a parameter's value says, its quotes already taken off: `^n` as a line break, `^'` as
 * `"` and `^^` as `^`. A `^` before anything else is kept as it is written.
 */
export function paramRead(value: string): string {
    return value.replace(/\^([n'^])/gu, (_, next: string) => {
        if (next === 'n') {
            return '\n';
        }
        return next === "'" ? '"' : next;
    });
}
