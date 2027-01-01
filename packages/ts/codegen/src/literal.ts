// String literals that say exactly the text they are given.

import { characters, hidden, type Language, spell } from './escape.ts';

/** The languages that have one quote for a string, the double one. */
const DOUBLE: ReadonlySet<Language> = new Set(['go', 'java', 'rust', 'swift']);

/** A quote a string literal may be written in: `single` (`'`) or `double` (`"`). */
export type Quote = 'single' | 'double';

/**
 * How a literal is written where the language leaves a choice: `quote`, the one to write where the
 * text gives no reason for the other, and `ascii`, whether every character beyond ASCII is written
 * as an escape, for a file that must be ASCII. By default in double quotes, with every character
 * that needs no escape written as itself, as Prettier, Black and rustfmt leave a literal. Rust, Go,
 * Java and Swift have one quote for a string, and write it whatever is preferred.
 */
export interface Style {
    readonly quote?: Quote;
    readonly ascii?: boolean;
}

/**
 * `text` as a string literal of `language`, quotes included, which the language reads back as
 * exactly `text` and as nothing else.
 *
 * - The backslash and the quote are escaped, and so is `$` in PHP's double quotes, so that nothing
 *   in the text is worked out as a variable. No literal is written in a form that works anything
 *   out (a template literal, an f-string, a heredoc), so `${`, `#{` and `{` are text like any
 *   other.
 * - Every control character, every character that shows as nothing or ends a line without being a
 *   line feed, and every space that is not U+0020 is written as an escape, and with `ascii` every
 *   character beyond ASCII too.
 * - The quote is the preferred one unless the other needs fewer escapes (PHP's double quotes count
 *   each `$` too). PHP's single quotes give way to double ones where a character needs any escape
 *   but `\\` and `\'`, and Rust, Go, Java and Swift have only double quotes.
 *
 * A text that holds half of a character, a surrogate without its pair, is refused with a
 * `TypeError`: the Rust crate takes text and nothing else.
 *
 * ```ts
 * literal('php', 'Say "$name"'); // `'Say "$name"'`
 * ```
 */
export function literal(language: Language, text: string, style: Style = {}): string {
    const ascii = style.ascii ?? false;
    const read = [...characters(text)];
    const quote = quoteOf(language, text, read, style.quote ?? 'double', ascii);
    const mark = quote === 'single' ? "'" : '"';
    let written = mark;
    for (const [character, point] of read) {
        if (character === '\\') {
            written += '\\\\';
        } else if (character === mark) {
            written += '\\' + mark;
        } else if (character === '$' && language === 'php' && quote === 'double') {
            written += String.raw`\$`;
        } else if (hidden(character, point, ascii)) {
            written += spell(language, character, point);
        } else {
            written += character;
        }
    }
    return written + mark;
}

/**
 * The quote `text`, whose characters are `read`, is written in: the one that needs fewer escapes,
 * and `preferred` where both need as many.
 */
function quoteOf(
    language: Language,
    text: string,
    read: readonly [string, number][],
    preferred: Quote,
    ascii: boolean,
): Quote {
    if (DOUBLE.has(language)) {
        return 'double';
    }
    const count = (wanted: string): number => text.split(wanted).length - 1;
    const single = count("'");
    let double = count('"');
    if (language === 'php') {
        if (read.some(([character, point]) => hidden(character, point, ascii))) {
            return 'double';
        }
        double += count('$');
    }
    if (preferred === 'single') {
        return double < single ? 'double' : 'single';
    }
    return single < double ? 'single' : 'double';
}
