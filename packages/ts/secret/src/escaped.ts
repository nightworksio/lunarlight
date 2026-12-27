// What a percent-encoded text stands for. A rule of an address asks for ASCII alone, a `/`, a `:`, an
// `@` or the letters of a key, and each may be written as an escape, as `bot<id>%3A<token>` is. So a
// rule reads what the text stands for, and what it withholds is found again in the text as it is
// written. A byte past ASCII is a part of a character, and stays an escape.

/** An escape of an ASCII character. */
const ESCAPE = /%[0-7][0-9A-Fa-f]/g;

/**
 * What `text` stands for: each percent-encoded ASCII character as the character, once, so `%253A`
 * is `%3A`.
 */
export function read(text: string): string {
    return text.replace(ESCAPE, (escape) => String.fromCharCode(parseInt(escape.slice(1), 16)));
}

/** Where in `text` the character stands that is at `readAt` of what it stands for. */
export function writtenAt(text: string, readAt: number): number {
    let at = readAt;
    for (const escape of text.matchAll(ESCAPE)) {
        if (escape.index >= at) {
            break;
        }
        // An escape is three characters long, and stands for one.
        at += 2;
    }
    return at;
}
