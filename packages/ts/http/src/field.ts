// The pieces RFC 9110 builds a field's grammar from (section 5.6): tokens and quoted strings, read
// the same way for every field made of them, as the Rust crate's `field` module reads them.

import { lower } from '@nightworksio/lunarlight-shared';

/** A token (section 5.6.2), from where it is asked for. */
const TOKEN = /[!#$%&'*+\-.^_`|~0-9A-Za-z]+/y;

/** The token at `at` of `text`, and where it ends; nothing where none is. */
export function tokenAt(text: string, at: number): readonly [string, number] | undefined {
    TOKEN.lastIndex = at;
    const found = TOKEN.exec(text)?.[0];
    return found === undefined ? undefined : [found, at + found.length];
}

/** Where the spaces and tabs from `at` of `text` end. */
export function blanksPast(text: string, at: number): number {
    let end = at;
    while (text[end] === ' ' || text[end] === '\t') {
        end += 1;
    }
    return end;
}

/** Whether `text` is a token, whole. */
export function isToken(text: string): boolean {
    return tokenAt(text, 0)?.[1] === text.length;
}

/**
 * The first byte of `value` at which a header cannot carry it as it is written, or nothing where it
 * can: a byte that is not printable ASCII or a space, or a space at either end. A control character
 * would end the header early and start another, a byte past ASCII is read differently by each
 * stack, and a space at an end is trimmed by some and kept by others. Every character before the
 * first that is refused is one byte, so its place is its byte.
 */
export function unwrittenAt(value: string): number | undefined {
    return /(?:^ )|[^ -~]|(?: $)/.exec(value)?.index;
}

/**
 * The rest of a quoted string at `at` of `text`, after its opening quote, with each escaped
 * character taken as itself (section 5.6.4), and where its closing quote ends. Nothing where it is
 * not closed, or holds a control character other than a tab: what is not whole is not read. Its
 * closing quote is found a character at a time, an escape and the character it escapes as one,
 * where a pattern would be tried again from every character of a long string that is not closed.
 */
export function quotedAt(text: string, at: number): readonly [string, number] | undefined {
    let end = at;
    for (;;) {
        const character = text[end];
        if (character === undefined) {
            return undefined;
        }
        if (character === '"') {
            break;
        }
        end += character === '\\' ? 2 : 1;
    }
    const value = text.slice(at, end).replace(/\\(.)/gsu, '$1');
    return /[^\P{Cc}\t]/u.test(value) ? undefined : [value, end + 1];
}

/**
 * The value of the parameter `name` among `parameters`, each a name in lower case and its value,
 * whatever the case of `name`, as the first that names it holds it.
 */
export function parameterIn<V>(
    parameters: readonly (readonly [string, V])[],
    name: string,
): V | undefined {
    const wanted = lower(name);
    return parameters.find(([held]) => held === wanted)?.[1];
}
