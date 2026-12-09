// The `application/x-www-form-urlencoded` form, as every implementation reads it.

import { lossy } from '@nightworksio/lunarlight-bytes';
import { percentDecode } from '@nightworksio/lunarlight-http';

/**
 * The name and the value of each field of `written`, a form or a query, in the order they are
 * written and decoded as the URL Standard decodes them: `+` is a space, `%2F` its byte, and what is
 * then no UTF-8 is U+FFFD. A field without `=` has an empty value, and nothing between two `&` is
 * no field.
 */
export function fields(written: string): [string, string][] {
    return written
        .split('&')
        .filter((field) => field !== '')
        .map((field) => {
            const at = field.indexOf('=');
            return at < 0
                ? [decoded(field), '']
                : [decoded(field.slice(0, at)), decoded(field.slice(at + 1))];
        });
}

/** `written` with `+` as a space and each `%XX` as its byte, read as UTF-8 with U+FFFD for what is none. */
function decoded(written: string): string {
    return lossy(percentDecode(written.replaceAll('+', ' ')));
}

/**
 * `text` without the run of `character` at its end, read a character at a time from the end, where
 * a pattern anchored at the end would be tried again from every character of a long run.
 */
export function trimmedEnd(text: string, character: string): string {
    let end = text.length;
    while (text.charAt(end - 1) === character) {
        end -= 1;
    }
    return text.slice(0, end);
}
