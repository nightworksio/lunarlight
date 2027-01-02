// Where a scalar, a line and the indentation of one start and end in a text, as the Rust crate's
// `places` finds them for an edit.

import { firstLineEnd } from '@nightworksio/lunarlight-shared';

import { lineStop } from './block.ts';
import { BLANKS, own } from './properties.ts';
import type { ScalarStyle } from './tokens.ts';

/**
 * Whether the event of a collection from `start` to `end` opens one in brackets. Such an event goes
 * on past its bracket, and past the white space and the comment after it. A block collection's is
 * empty, or ends at its first entry after an anchor, which may start with a bracket of its own, as
 * the item of `- [a]` does. @internal
 */
export function opensFlow(chars: readonly string[], start: number, end: number): boolean {
    const at = own(chars, start);
    return end > at && (chars[at] === '[' || chars[at] === '{');
}

/**
 * Where the scalar of `style` whose event is from `start` to `end` ends itself: a quoted one past its
 * closing quote, where the parser's goes on over the comment after it, and a block with its last
 * line that holds anything. No other scalar ends in white space. @internal
 */
export function scalarEnd(
    chars: readonly string[],
    start: number,
    end: number,
    style: ScalarStyle,
): number {
    const quoted = style === 'single' || style === 'double';
    return quoted ? closing(chars, start) : trimmed(chars, end);
}

/**
 * Where the quoted scalar whose properties start at `start` ends: past its closing quote. A `'` is
 * written twice inside single quotes, and `\` escapes the character after it inside double quotes.
 */
function closing(chars: readonly string[], start: number): number {
    const at = own(chars, start);
    const quote = chars[at];
    // The parser read the scalar, so its closing quote stands before the end of the text.
    for (let index = at + 1; ; index++) {
        const character = chars[index];
        if (quote === '"' && character === '\\') {
            index++;
        } else if (character === quote) {
            // A `'` written twice inside single quotes is one. The parser refuses a `'` right after
            // a closing `"`, so only a single quote is ever doubled.
            if (chars[index + 1] !== "'") {
                return index + 1;
            }
            index++;
        }
    }
}

/**
 * The column of character `at`: how many characters stand before it on its line, past a byte order
 * mark that starts the line, which is no part of it to the parser. @internal
 */
export function column(chars: readonly string[], at: number): number {
    let line = at;
    while (line > 0 && chars[line - 1] !== '\n' && chars[line - 1] !== '\r') {
        line--;
    }
    // What `at` names is a key or a dash, never a mark.
    while (chars[line] === '\uFEFF') {
        line++;
    }
    return at - line;
}

/**
 * The column of the `-` that the line of character `start` holds just before it, past white space
 * alone: that of the item a scalar at `start` is. @internal
 */
export function dash(chars: readonly string[], start: number): number | undefined {
    let at = start;
    while (chars[at - 1] === ' ' || chars[at - 1] === '\t') {
        at--;
    }
    return chars[at - 1] === '-' ? column(chars, at - 1) : undefined;
}

/** `end` moved back over the white space and the line breaks before it. */
function trimmed(chars: readonly string[], end: number): number {
    let at = end;
    while (BLANKS.includes(chars[at - 1])) {
        at--;
    }
    return at;
}

/**
 * A scalar's `end` moved back over the indentation of its line, where something is written after
 * it on that line: to the start of the line.
 *
 * Spaces before a scalar's end are always the indentation of a line: a block scalar's span runs on
 * past its last character, over line breaks and onto the next line's indentation, which is spaces
 * alone, and a value written as nothing stands where the next thing is written, which the walker
 * tells from a line of the value's own mapping before it asks. Every other scalar ends on a
 * character of its own, and stays where it is. @internal
 */
export function unindented(chars: readonly string[], end: number): number {
    let at = end;
    while (chars[at - 1] === ' ') {
        at--;
    }
    const next = chars[end];
    return next !== undefined && !BLANKS.includes(next) ? at : end;
}

/** The line end of the text's first line, or `\n` for a text of one line. */
export function lineEnd(chars: readonly string[]): string {
    // YAML reads a lone `\r` as a line break, so it is one a text may be written with.
    return firstLineEnd(chars) ?? '\n';
}

/** Where the line `end` is on ends, past its line end, or `end` itself where a line starts. */
export function afterLine(chars: readonly string[], end: number): number {
    if (end === 0 || chars[end - 1] === '\n' || chars[end - 1] === '\r') {
        return end;
    }
    const at = lineStop(chars, end);
    const pair = chars[at] === '\r' && chars[at + 1] === '\n';
    return Math.min(at + (pair ? 2 : 1), chars.length);
}
