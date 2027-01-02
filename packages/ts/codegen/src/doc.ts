// Text from anywhere, written so that whatever reads a doc comment takes it as plain text, as the
// Rust crate writes it.
//
// A doc comment has more readers than the language it is in. Rustdoc and an editor's hover read it
// as Markdown, and rustdoc runs each code block of it as a test of the crate. Python's `doctest`
// runs every line after `>>>`. The tools of PHP and TypeScript read a tag, `@var` or `{@link}`, as
// an instruction. Some readers take it as HTML. So a description copied from a stranger's file
// into a doc comment can run code on the machine that tests what was generated, change what a
// static analysis believes of a type, and show a link that leads elsewhere than it says.

import { trimmed } from '@nightworksio/lunarlight-shared';

import { characters } from './escape.ts';
import { lines } from './writer.ts';

/**
 * The characters written after a backslash wherever they stand. Markdown reads the backslash
 * before a mark as that mark alone, and each of these starts or ends something in it: the
 * backslash an escape, `` ` `` code and a fence, `*` and `_` emphasis, a list and a rule, `[` and
 * `]` a link, a footnote and Rust's link to an item, `|` a table, `~` a fence and text struck out.
 * `@` starts a tag of PHPDoc, JSDoc and TSDoc, alone or after `{`, and an address that is linked.
 */
export const ESCAPED: readonly string[] = ['\\', '`', '*', '_', '[', ']', '|', '~', '@'];

/**
 * The characters written as the entity that names them, wherever they stand. A reader of HTML
 * knows no backslash, and one of Markdown reads an entity as its character, so both take these for
 * text: `<` starts a tag and a link, `&` an entity, which could spell any character without
 * showing it, and `>` a quote, and three of them a line `doctest` runs.
 */
export const NAMED: ReadonlyMap<string, string> = new Map([
    ['&', '&amp;'],
    ['<', '&lt;'],
    ['>', '&gt;'],
]);

/**
 * The characters written after a backslash where a line starts with one: `#` a heading, `+` and
 * `-` a list, `-` and `=` the line under a heading and `-` a rule, `:` a table's second row, a
 * definition and a field of reStructuredText, and `.` a directive of it.
 */
export const START: readonly string[] = ['#', '+', '-', '=', ':', '.'];

/**
 * `text` written so that a doc comment's readers take it for plain text, a line for each of its
 * lines, to be handed to a writer's `doc`.
 *
 * A line loses the spaces and tabs around it, since four spaces start a block of code, which
 * rustdoc runs, and two at the end break the line. Each character Markdown, HTML or a tag gives a
 * meaning is written so that it has none:
 *
 * - `` \ ` * _ [ ] | ~ @ `` each after a backslash, wherever it stands;
 * - `&`, `<` and `>` as `&amp;`, `&lt;` and `&gt;`;
 * - `#`, `+`, `-`, `=`, `:` and `.` after a backslash where a line starts with one, and so is the
 *   `.` or `)` after the digits a line starts with, which number a list;
 * - the `:` before a `/` and the `.` after `www`, in either case, after a backslash, so that no
 *   address is linked.
 *
 * An empty line stays, and parts two paragraphs. What is left as it is reads the same to every
 * reader: `{` and `}`, which open a tag only with its `@`, quotes, and the marks rustdoc alone
 * writes in another way, `--` and `...`.
 *
 * ```ts
 * inert('See [`exit`]'); // 'See \\[\\`exit\\`\\]'
 * inert('    exit(1);\n@var int'); // 'exit(1);\n\\@var int'
 * ```
 */
export function inert(text: string): string {
    return lines(text)
        .map((line) => plain(trimmed(line, ' \t')))
        .join('\n');
}

/** `line`, which no space starts, as {@link inert} writes a line. */
function plain(line: string): string {
    // The digits are of ASCII, one unit each, so as many characters as units start the line.
    const digits = line.length - line.replace(/^\d+/, '').length;
    const read = [...characters(line)];
    let written = '';
    // How many of the letter `w` stand before this character, unbroken.
    let ws = 0;
    for (const [at, [character]] of read.entries()) {
        const named = NAMED.get(character);
        if (named === undefined) {
            const marks =
                ESCAPED.includes(character) ||
                (at === 0 && START.includes(character)) ||
                (at > 0 && at === digits && (character === '.' || character === ')')) ||
                (character === ':' && read[at + 1]?.[0] === '/') ||
                (character === '.' && ws >= 3);
            written += marks ? `\\${character}` : character;
        } else {
            written += named;
        }
        ws = character === 'w' || character === 'W' ? ws + 1 : 0;
    }
    return written;
}

/**
 * `text` as Markdown's inline code, which nothing in it ends: between runs of `` ` `` one longer
 * than the longest it holds, on one line, a space for each end of a line within it.
 *
 * A space stands inside each run where the text starts or ends with a `` ` `` or a space, since
 * Markdown takes one space off each side of such a span, and a text of nothing is a span of one
 * space. Markdown reads nothing between the runs but the characters, so nothing there is escaped;
 * a reader that knows no Markdown reads the text as it would any other, and is handed
 * {@link inert} text instead.
 *
 * ```ts
 * span('user.name'); // '`user.name`'
 * span('a `b` c'); // '``a `b` c``'
 * ```
 */
export function span(text: string): string {
    const code = lines(text).join(' ');
    let longest = 0;
    let run = 0;
    for (const [character] of characters(code)) {
        run = character === '`' ? run + 1 : 0;
        longest = Math.max(longest, run);
    }
    if (code === '') {
        return '` `';
    }
    const fence = '`'.repeat(longest + 1);
    const pad = !/^ *$/.test(code) && /^[` ]|[` ]$/.test(code) ? ' ' : '';
    return fence + pad + code + pad + fence;
}

/**
 * `text`, Markdown that is kept, written so that it holds no block of code, for the doc comment of
 * a language whose tools run one.
 *
 * Rustdoc compiles and runs every block of code it reads as Rust, as a test of the crate the
 * comment is in, and it reads one as Rust unless the block names another language. Markdown opens
 * a block in two ways: with a fence, three or more `` ` `` or `~` in a row, and with a line
 * indented by four columns, which a tab reaches too. Either can stand in a quote or in an item of
 * a list, and a text that follows Markdown's rules less closely than rustdoc's reader does cannot
 * say where each starts and ends. So none is left to find: each `` ` `` and `~` of three or more in
 * a row is written after a backslash, a tab as a space, and four spaces or more in a row as three.
 *
 * What a block held is read as the text around it, and everything else of the Markdown stays.
 *
 * @internal
 */
export function blockless(text: string): string {
    return (
        text
            .replaceAll('\t', ' ')
            // Four and then any more, as a counted space without an end takes stack for each.
            .replaceAll(/ {4} */gu, '   ')
            .replaceAll(/`{3,}|~{3,}/gu, (run) => run.replaceAll(/[`~]/gu, String.raw`\$&`))
    );
}
