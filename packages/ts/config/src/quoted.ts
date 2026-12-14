// A value as an environment file spells it, and the value it spells, as the Rust crate reads and
// writes it.
//
// Compose reads this file and expands `$NAME` and `${NAME}` in every value that is not single-
// quoted. A value is therefore written so that Compose reads back exactly that value, and read the
// way Compose reads it. A value in double quotes takes the backslash escapes `\\`, `\"` and `\$`
// and the control characters `\a`, `\b`, `\f`, `\n`, `\r`, `\t` and `\v`, and `$$` stands for one
// `$`; any other backslash is itself. A value in single quotes is taken as written apart from `\'`.
// Either may go on over several lines, up to its closing quote. An unquoted value ends at ` #` and
// loses the white space before it, and `$$` stands for one `$` there too.

import { trimmedEnd } from '@nightworksio/lunarlight-bytes';

import { DotenvValue } from './value.ts';

const ESCAPES: Readonly<Record<string, string>> = {
    '\\': '\\',
    $: '$$',
    a: '\u0007',
    b: '\b',
    f: '\f',
    n: '\n',
    r: '\r',
    t: '\t',
    v: '\v',
};

/**
 * The value as it is written into the file: as it is where it holds nothing but letters, digits
 * and `_-./:@+,=%~`, and otherwise in double quotes with every `\`, `"` and `$` escaped, and `\n`
 * and `\r` written as their escapes so that the value stays on its line.
 */
export function written(value: string): string {
    if (plain(value)) {
        return value;
    }
    const escaped = value
        .replace(/[\\"$]/gu, String.raw`\$&`)
        .replaceAll('\n', String.raw`\n`)
        .replaceAll('\r', String.raw`\r`);
    return `"${escaped}"`;
}

/**
 * The value as it is written before `tail`, what stays of its line after it: as {@link written}
 * writes it, and in double quotes where it is plain and Compose would read `tail`, or a comment
 * right after the `=`, as more of it. A quoted value ends at its quote, and whatever follows on the
 * line is not read; a plain one runs on to ` #`.
 */
export function writtenBefore(value: string, tail: string): string {
    const out = written(value);
    if (!plain(value) || bare(`${out}${tail}`.replace(/^[ \t]+/u, '')) === out) {
        return out;
    }
    return `"${value}"`;
}

/** Whether `value` is written as it is: it holds nothing but letters, digits and `_-./:@+,=%~`. */
function plain(value: string): boolean {
    return /^[A-Za-z0-9_\-./:@+,=%~]*$/u.test(value);
}

/**
 * The value of a quoted setting whose quote is at `at` of `text`, and where its closing quote is:
 * nothing where `at` holds no quote, or no quote closes it.
 */
export function closed(text: string, at: number): readonly [DotenvValue, number] | undefined {
    const quote = text[at];
    if (quote !== '"' && quote !== "'") {
        return undefined;
    }
    let inside = '';
    let escaping = false;
    for (let index = at + 1; index < text.length; index++) {
        const character = text.charAt(index);
        if (character === quote && !escaping) {
            return [quotedValue(quote, inside), index];
        }
        if (escaping) {
            escaping = false;
            inside += (character === quote ? '' : '\\') + character;
        } else if (character === '\\') {
            escaping = true;
        } else {
            inside += character;
        }
    }
    return undefined;
}

/**
 * The value `inside` quotes `quote` holds: as it is written in single quotes, and with its escapes
 * read in double ones.
 */
function quotedValue(quote: string, inside: string): DotenvValue {
    if (quote === "'") {
        return new DotenvValue(inside, false);
    }
    const escaped = escapes(inside);
    return new DotenvValue(escaped.replaceAll('$$', '$'), refers(escaped));
}

/**
 * The value of a setting whose text after its `=` is `raw` and holds no quoted value. An opening
 * quote nothing closes is kept as written.
 */
export function unquoted(raw: string): DotenvValue {
    const text = raw.replace(/^[ \t]+/u, '');
    if (text.startsWith('"') || text.startsWith("'")) {
        return new DotenvValue(text, false);
    }
    const value = bare(text);
    return new DotenvValue(value.replaceAll('$$', '$'), refers(value));
}

/**
 * The value an unquoted `text` holds, from its first character: up to ` #`, and white space at its
 * end gone. What follows is a comment, or white space before one, which is not the value's.
 */
export function bare(text: string): string {
    const cut = text.indexOf(' #');
    return trimmedEnd(cut < 0 ? text : text.slice(0, cut), ' \t\r\v\f');
}

/** The escapes a double-quoted value takes, with `\$` kept as the `$$` that stands for one `$`. */
function escapes(inside: string): string {
    return inside.replace(
        /\\([\s\S])/gu,
        (escape: string, character: string) => ESCAPES[character] ?? escape,
    );
}

/**
 * Whether Compose expands a reference: a `$` that is not one of a `$$`, before `{`, a letter or
 * `_`. The `$$` pair from the left, so a run of `$` refers where its length is odd and what follows
 * it can begin a name. Each run is measured, where a pattern that repeats the pair takes a frame of
 * the stack for each and runs out on a run of some millions.
 */
function refers(value: string): boolean {
    for (let run = value.indexOf('$'); run >= 0;) {
        let end = run;
        while (value[end] === '$') {
            end += 1;
        }
        if ((end - run) % 2 === 1 && /[{_A-Za-z]/.test(value.charAt(end))) {
            return true;
        }
        run = value.indexOf('$', end);
    }
    return false;
}
