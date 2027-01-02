// JSON-LD written into a page, so that no value can end its element, as the Rust crate writes it.
//
// The text of a script element runs to the first `</script`, and a `<!--` in it changes where that
// is, whatever the JSON around them says. A value a stranger gave, a review or a name, could
// otherwise close the element and write markup of its own after it. Every `<` is written as
// `\u003c`, which JSON reads back as `<`, so no markup can start in it. Every `&` is written as
// `\u0026`, so a reader that reads the references HTML writes in a script, as some do, finds none,
// and a `&quot;` in a string cannot end it there. The data reads as it was given.

import { Limits, parse } from '@nightworksio/lunarlight-json';

import { TYPE } from './page.ts';

/**
 * `json`, a JSON text, as the text of a script element: each `<` written as `\u003c` and each `&`
 * as `\u0026`, which can only stand in a string and which every reader reads back as itself, and a
 * byte order mark before it left out, as `JSON.parse` takes none. Everything else stays as it is
 * written.
 *
 * @throws {JsonError} where the text is not one JSON value, or is past `limits`: a text that is not
 * JSON is not written as though it were
 */
export function scriptText(json: string, limits: Limits = new Limits()): string {
    parse(json, limits);
    const text = json.startsWith('\uFEFF') ? json.slice(1) : json;
    return text.replaceAll('<', String.raw`\u003c`).replaceAll('&', String.raw`\u0026`);
}

/**
 * `json` as a whole script element of type {@link TYPE}, its text written by {@link scriptText}.
 *
 * @throws {JsonError} as {@link scriptText}
 */
export function script(json: string, limits: Limits = new Limits()): string {
    return `<script type="${TYPE}">${scriptText(json, limits)}</script>`;
}
