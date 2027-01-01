// A step's summary, as the Rust crate writes one: text quoted in it that is no markup, and a
// summary kept within the size a runner takes.

import { byteLength } from '@nightworksio/lunarlight-shared';
import { shownLines } from '@nightworksio/lunarlight-shown';

/**
 * The most bytes one step's summary may hold on GitHub Actions. A runner refuses a summary over it,
 * and then shows none of it.
 */
export const MOST_STEP_SUMMARY_BYTES = 1_048_576;

/** Each character Markdown or HTML would read as syntax. */
const SYNTAX = /[&<>!#$*:@[\\\]_`|~]/g;

/** The characters of {@link SYNTAX} HTML names; every other is shown by its number. */
const NAMED: ReadonlyMap<string, string> = new Map([
    ['&', '&amp;'],
    ['<', '&lt;'],
    ['>', '&gt;'],
]);

/**
 * `text` quoted in Markdown, such as a step's summary, so that it shows what it is and does nothing
 * else: the Rust crate's `Inline`.
 *
 * Each character Markdown or HTML reads as syntax is written as the character reference that shows
 * it, `&`, `<` and `>` as `&amp;`, `&lt;` and `&gt;` and the rest by their number; the dot of
 * `www.` as `&#46;`, which GitHub would make a link of; a control character, or one that shows as
 * nothing, as its escape, as `shown` writes it; and text of several lines keeps them, joined by
 * `<br>`, so no line of the summary begins with quoted text.
 *
 * ```ts
 * inline('[link](https://evil.example)\n# heading');
 * // '&#91;link&#93;(https&#58;//evil.example)<br>&#35; heading'
 * ```
 */
export function inline(text: string): string {
    return shownLines(text)
        .split('\n')
        .map((line) =>
            line
                .replace(SYNTAX, (one) => NAMED.get(one) ?? `&#${Number(one.codePointAt(0))};`)
                .replace(/(?<=www)\./gi, '&#46;'),
        )
        .join('<br>');
}

/** What a summary left out to fit, for the line that says so. */
export interface LeftOut {
    /** The most bytes the summary was given. */
    readonly limit: number;
    /** How many sections it left out. */
    readonly left: number;
    /** How many sections it was handed. */
    readonly total: number;
}

/**
 * `head`, then as many of `sections` as fit, in their order, never longer than `within` bytes of
 * UTF-8, by default what GitHub Actions takes for one step: the Rust crate's `Summary`.
 *
 * Where a section is left out, the summary ends with the line `leftOut` words for what was left
 * out, and a limit too small for the head and that line writes nothing at all. The sections are in
 * the order they matter, since the last are the first to go.
 *
 * ```ts
 * const sections = ['\n### one\n\n- the first\n', '\n### two\n\n- the second\n'];
 * summary('## checks\n', sections, (cut) => `\n${cut.left} of ${cut.total} left out.\n`, 50);
 * // '## checks\n\n### one\n\n- the first\n\n1 of 2 left out.\n'
 * ```
 */
export function summary(
    head: string,
    sections: readonly string[],
    leftOut: (cut: LeftOut) => string,
    within: number = MOST_STEP_SUMMARY_BYTES,
): string {
    // How many bytes the head and the first `kept` sections are, for each `kept` from none.
    let size = byteLength(head);
    const sizes = [size];
    for (const one of sections) {
        size += byteLength(one);
        sizes.push(size);
    }
    for (let kept = sections.length; kept >= 0; kept -= 1) {
        const left = sections.length - kept;
        const omitted = left === 0 ? '' : leftOut({ limit: within, left, total: sections.length });
        if (Number(sizes[kept]) + byteLength(omitted) <= within) {
            return head + sections.slice(0, kept).join('') + omitted;
        }
    }
    return '';
}
