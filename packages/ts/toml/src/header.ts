// Where a table's header is written over when the table is renamed, and the line a character is
// on, which an edit of a TOML file finds in its text.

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
