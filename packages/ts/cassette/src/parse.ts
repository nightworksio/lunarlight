import { jsonTree } from '@nightworksio/lunarlight-bytes';

/**
 * The value the JSON `text` holds, or nothing where it is none: also where it nests deeper than
 * the Rust reader reads, holds a number no double holds, or escapes half of a character. Every
 * reader of the format refuses those alike.
 */
export function parsed(text: string): { readonly value: unknown } | undefined {
    const read = jsonTree(text);
    return read === undefined ? undefined : { value: read[0] };
}

/** A space JSON allows around a value. */
const SPACE = /[ \t\n\r]/u;

/**
 * `text` without the spaces JSON allows around a value. Each end is read a character at a time,
 * where a pattern anchored at the end would be tried again from every character of a long run.
 */
export function trimmed(text: string): string {
    let start = 0;
    while (SPACE.test(text.charAt(start))) {
        start += 1;
    }
    let end = text.length;
    while (SPACE.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(start, end);
}
