// Where a table's header is written over when the table is renamed, the line a character is on, and
// the line after an item, which an edit of a TOML file finds in its text.

/**
 * Where a header's key path to the table taken out, which runs from `from` to `to` in `text`, is
 * written over, where the text after it resumes, and what is written in its place: for its own
 * header, the line at `header`, the whole of it, brackets and all, as `[named]`, or `[[named]]`
 * where it goes as an `item`; for a header within it, the keys alone, as `named`, so that the keys
 * past them stay.
 */
export function renamed(
    text: string,
    from: number,
    to: number,
    header: number | undefined,
    named: string,
    item: boolean,
): [number, number, string] {
    const line = lineOf(text, from);
    const open = line + spaces(text, line);
    const brackets = text.startsWith('[[', open) ? 2 : 1;
    if (line === header) {
        return [open, to + spaces(text, to) + brackets, item ? `[[${named}]]` : `[${named}]`];
    }
    return [open + brackets + spaces(text, open + brackets), to, named];
}

/** How many spaces and tabs `text` holds from `at` on. */
function spaces(text: string, at: number): number {
    let end = at;
    while (text[end] === ' ' || text[end] === '\t') {
        end += 1;
    }
    return end - at;
}

/**
 * Where the line of `text` that the character `at` is on starts. `at` is a key's or an item's first
 * character, never a line end, so the search may start on it.
 */
export function lineOf(text: string, at: number): number {
    return text.lastIndexOf('\n', at) + 1;
}

/**
 * Where the line after the one `at` is on starts, and whether a `,` is between the two: `at` is the
 * end of an array's item, and nothing else is after it on its line but spaces and a comment.
 * `undefined` where something is, as the `]` of the array.
 *
 * It is read a step at a time, each character once: the spaces, the `,`, the spaces after it, and
 * what a comment or a line end starts with. A file that was read ends each of the two in a `\n`
 * here, as the array is closed after it.
 */
export function lineAfter(text: string, at: number): { comma: boolean; next: number } | undefined {
    let end = at + spaces(text, at);
    const comma = text[end] === ',';
    if (comma) {
        end += 1;
        end += spaces(text, end);
    }
    if (!/[#\r\n]/u.test(text.charAt(end))) {
        return undefined;
    }
    return { comma, next: text.indexOf('\n', end) + 1 };
}
