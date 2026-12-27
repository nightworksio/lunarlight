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
    return text.replace(ESCAPE, (escape) =>
        String.fromCodePoint(Number.parseInt(escape.slice(1), 16)),
    );
}

/** An escape of an ASCII character where it is looked for. */
const HERE = /%[0-7][0-9A-Fa-f]/y;

/**
 * Where in `text` the character stands that is `readAt` past the one at `from`, in what the text
 * stands for.
 */
export function writtenAt(text: string, readAt: number, from = 0): number {
    let at = from;
    for (let left = readAt; left > 0; left -= 1) {
        HERE.lastIndex = at;
        at += HERE.test(text) ? 3 : 1;
    }
    return at;
}
