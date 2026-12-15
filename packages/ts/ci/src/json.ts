// JSON on one line of a CI's log, which no runner reads as a command, as the Rust crate writes it.

import { parse } from '@nightworksio/lunarlight-json';
import { isInvisible } from '@nightworksio/lunarlight-shown';

/** The control characters, which a log acts on. */
const CONTROL = /\p{Cc}/u;

/** The white space JSON takes between its tokens. */
const SPACE: ReadonlySet<string> = new Set([' ', '\t', '\r', '\n']);

/**
 * Whether a log acts on `character`, one code point: the `#` that starts a command and every control
 * character.
 */
function actedOn(character: string): boolean {
    return character === '#' || CONTROL.test(character);
}

/**
 * The JSON `text` on one line of a log, which no runner reads as a command and every JSON reader
 * reads as `text`, or nothing where `text` is no JSON within `json`'s default limits.
 *
 * The white space between its tokens is left out, and a string holds a line break only as its
 * escape, so it is one line, and it starts with `{`, `[`, `"`, a digit, `-` or a literal: never with
 * the `::` of a workflow command. The commands that start anywhere in a line all start with `##`,
 * which only a string can hold, so every `#` in a string is written as `\u0023`. Every control
 * character, a line or paragraph separator and every format character `shown` lists is written as
 * its escape too, in UTF-16 as JSON escapes: a runner's search for a command skips a zero-width
 * character, and a viewer may end a line at a separator.
 *
 * Every other token is written as it is: a number keeps its spelling, so `1.0`, `-0`, `1e21` and an
 * integer past any double read as they were written, and the line is the Rust crate's for the same
 * text.
 *
 * ```ts
 * inertJson('{ "note": "x ##vso[task.complete]" }'); // '{"note":"x \\u0023\\u0023vso[task.complete]"}'
 * ```
 */
export function inertJson(text: string): string | undefined {
    try {
        parse(text);
    } catch {
        return undefined;
    }
    let inert = '';
    let quoted = false;
    let escaping = false;
    for (const character of text) {
        if (!quoted) {
            if (!SPACE.has(character)) {
                quoted = character === '"';
                inert += character;
            }
        } else if (escaping) {
            // An escape is ASCII, and is kept as it is written.
            escaping = false;
            inert += character;
        } else if (character === '\\') {
            escaping = true;
            inert += character;
        } else if (actedOn(character) || isInvisible(character)) {
            inert += escaped(character);
        } else {
            quoted = character !== '"';
            inert += character;
        }
    }
    return inert;
}

/** `character` as JSON's escapes of its UTF-16 code units. */
function escaped(character: string): string {
    let written = '';
    for (let at = 0; at < character.length; at += 1) {
        written += String.raw`\u${character.charCodeAt(at).toString(16).padStart(4, '0')}`;
    }
    return written;
}
