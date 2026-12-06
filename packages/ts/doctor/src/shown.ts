// Text from elsewhere, written so that a terminal shows what it is: the rule a report's text writes
// every value by, for a tool that prints names or output it did not write itself.

/**
 * The characters that show as nothing and still change what a reader sees, each written as its
 * escape: the format characters of Unicode that have no mark of their own, and the two separators
 * that end a line without being a line feed. They are listed, and not asked of a table, so that
 * every implementation escapes exactly the same ones.
 */
const INVISIBLE: readonly (readonly [number, number])[] = [
    // The soft hyphen.
    [0xad, 0xad],
    // The Arabic letter mark, which turns the direction of text.
    [0x61c, 0x61c],
    // The Mongolian vowel separator.
    [0x180e, 0x180e],
    // Zero-width spaces and joiners, and the left-to-right and right-to-left marks.
    [0x200b, 0x200f],
    // The line and paragraph separators, and the embeddings and overrides of direction.
    [0x2028, 0x202e],
    // The word joiner, the invisible operators and the isolates.
    [0x2060, 0x206f],
    // The byte order mark, a zero-width space anywhere but first.
    [0xfeff, 0xfeff],
    // The interlinear annotation marks.
    [0xfff9, 0xfffb],
    // The format controls of Egyptian hieroglyphs.
    [0x13430, 0x1343f],
    // The format controls of shorthand.
    [0x1bca0, 0x1bca3],
    // The format controls of musical notation.
    [0x1d173, 0x1d17a],
    // The tag characters, which spell text nobody sees.
    [0xe0000, 0xe007f],
];

/** Whether the character `point` is a control character or one of {@link INVISIBLE}. */
export function escaped(point: number): boolean {
    return (
        point <= 0x1f ||
        (point >= 0x7f && point <= 0x9f) ||
        INVISIBLE.some(([first, last]) => point >= first && point <= last)
    );
}

/** The escape of an escaped character, as Rust's `char::escape_default` writes it. */
function escape(character: string, point: number): string {
    switch (character) {
        case '\t':
            return '\\t';
        case '\n':
            return '\\n';
        case '\r':
            return '\\r';
        default:
            return `\\u{${point.toString(16)}}`;
    }
}

/**
 * One value, such as a name or a path, written so that nothing in it acts on the terminal or
 * hides from the reader.
 *
 * A name read from somewhere else, such as a directory in a repository that was scanned, is
 * whatever its author chose. Printed as it came, a line break in it starts a line that reads as the
 * tool's own, an escape sequence moves the cursor, clears the screen or recolours what follows, and
 * a carriage return lets the rest of the name write over the start of the line. So every control
 * character is written as its escape: `\n`, `\r` and `\t` for those three, and `\u{1b}` and the
 * like for the rest.
 *
 * A character that shows as nothing can still change what is read. A right-to-left override
 * (U+202E) shows the text after it backwards, so a value can read as another than it is, and a
 * zero-width space makes two different names look the same. Each of these is written as its escape
 * too, such as `\u{202e}`. The cost is that a value which uses one honestly, an emoji joined from
 * several or a word in a script that needs a joiner, shows its parts and the escape between them.
 * Every other character, a combining mark or an emoji among them, is written as itself.
 *
 * The escapes are those of Rust's `char::escape_default`, and the Rust crate and the PHP package
 * write the same text the same way.
 *
 * ```ts
 * shown('invoice‮fdp.exe\n'); // 'invoice\\u{202e}fdp.exe\\n'
 * ```
 */
export function shown(value: string): string {
    let written = '';
    for (const character of value) {
        const point = Number(character.codePointAt(0));
        written += escaped(point) ? escape(character, point) : character;
    }
    return written;
}

/**
 * Text of several lines, such as the output of a command, written so that it keeps its lines and
 * nothing in any of them acts on the terminal or hides from the reader.
 *
 * Each line is written as {@link shown} writes a value, and the lines are joined by `\n`. A line
 * ends at `\n`, and a `\r` before it belongs to the ending, so text written with `\r\n` comes out
 * with `\n` alone. A `\r` that ends the text belongs to the ending too, and is left out. A `\r`
 * anywhere else would send the cursor back over what the line said, and is escaped. So the line
 * breaks of what this returns are the text's own and nothing else.
 *
 * ```ts
 * shownLines('first\r\nsecond\rthird​\n'); // 'first\nsecond\\rthird\\u{200b}\n'
 * ```
 */
export function shownLines(text: string): string {
    return text
        .split('\n')
        .map((line) => shown(line.endsWith('\r') ? line.slice(0, -1) : line))
        .join('\n');
}
