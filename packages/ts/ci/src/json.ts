// JSON on one line of a CI's log, which no runner reads as a command, as the Rust crate writes it.

import { isControl } from '@nightworksio/lunarlight-shared';
import { Limits, parse } from '@nightworksio/lunarlight-json';
import { isInvisible } from '@nightworksio/lunarlight-shown';

/** The white space JSON takes between its tokens. */
const SPACE: ReadonlySet<string> = new Set([' ', '\t', '\r', '\n']);

/**
 * Whether a log acts on `character`, one code point: the `#` that starts a command and every control
 * character.
 */
function actedOn(character: string): boolean {
    return character === '#' || isControl(Number(character.codePointAt(0)));
}

/**
 * The JSON `text` on one line of a log, which no runner reads as a command and every JSON reader
 * reads as `text`, or nothing where `text` is no JSON within `limits`, `json`'s default ones where
 * they are left out. A tool's findings can be larger than the megabyte `json` reads by default, and
 * the caller that knows how large they may be says so, so they are written on one line too: the
 * Rust crate's `inert_json_within`.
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
 * text. Nothing but the limits is the caller's to choose: a `#` in a string is written as `\u0023`
 * however large the text, as it is what keeps a runner from reading `##vso[...]`, `##[error]` and
 * the like in a string as a command, and whatever reads the line as JSON reads `#` back from it.
 *
 * ```ts
 * inertJson('{ "note": "x ##vso[task.complete]" }'); // '{"note":"x \\u0023\\u0023vso[task.complete]"}'
 * ```
 */
export function inertJson(text: string, limits: Limits = new Limits()): string | undefined {
    try {
        parse(text, limits);
    } catch {
        return undefined;
    }
    let inert = '';
    let quoted = false;
    let escaping = false;
    // A byte order mark the parser takes before the value is no part of it, and is a format
    // character a line may not start with.
    for (const character of text.startsWith('\uFEFF') ? text.slice(1) : text) {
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
