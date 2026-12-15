// A JSON value on one line of a CI's log, which no runner reads as a command, as the Rust crate
// writes it.

import { isInvisible } from '@nightworksio/lunarlight-shown';

/** A value JSON writes: what `JSON.parse` gives. */
export type Json =
    null | boolean | number | string | readonly Json[] | { readonly [key: string]: Json };

/**
 * `value` as JSON on one line of a log, which no runner reads as a command and every JSON reader
 * reads as `value`.
 *
 * It is written with no space between its tokens, and a string holds a line break only as its
 * escape, so it is one line, and it starts with `{`, `[`, `"`, a digit, `-` or a literal: never
 * with the `::` of a workflow command. The commands that start anywhere in a line all start with
 * `##`, which only a string can hold, so every `#` is written as `#`. Every control
 * character, a line or paragraph separator and every format character `shown` lists is written as
 * its escape too, in UTF-16 as JSON escapes: a runner's search for a command skips a zero-width
 * character, and a viewer may end a line at a separator. Every other character is written as
 * itself.
 *
 * Members are written in the order the object holds them; the Rust crate writes them in the order
 * of their keys, so the two write one line where the keys are in that order.
 *
 * ```ts
 * inertJson({ note: 'x ##vso[task.complete]' }); // '{"note":"x \\u0023\\u0023vso[task.complete]"}'
 * ```
 */
export function inertJson(value: Json): string {
    let inert = '';
    for (const character of JSON.stringify(value)) {
        inert += actedOn(character) ? escaped(character) : character;
    }
    return inert;
}

/** The `#` and the control characters, which a log acts on. */
const ACTED_ON = /^[#\p{Cc}]$/u;

/**
 * Whether a runner or a viewer could act on `character` in JSON written on one line: the `#` every
 * command that starts anywhere in a line starts with, a control character, and one that shows as
 * nothing or ends a line. None of them is JSON's syntax, so each stands in a string, where its
 * escape reads as itself.
 */
function actedOn(character: string): boolean {
    return ACTED_ON.test(character) || isInvisible(character);
}

/** `character` as JSON's escapes of its UTF-16 code units. */
function escaped(character: string): string {
    let written = '';
    for (let at = 0; at < character.length; at += 1) {
        written += `\\u${character.charCodeAt(at).toString(16).padStart(4, '0')}`;
    }
    return written;
}
