// The raw line ends and tabs writers leave inside a block's strings, taken as the escapes they
// stand for, as the Rust crate takes them.
//
// JSON allows no control character in a string as it is written, and a strict reader refuses a
// block whose text holds a line break pasted from an editor into an answer or a step. Such blocks
// are common on real pages, and the data in them is plain. So a carriage return, a line feed or a
// tab inside a string is written as its escape, `\r`, `\n` or `\t`, before the block is read, and
// nothing else is changed. Valid JSON has no such character in a string, so this leaves it as it
// is, and a block that is JSON reads as it would without it.

/** The escape each character taken inside a string is written as. */
const ESCAPES: Readonly<Record<string, string>> = {
    '\r': String.raw`\r`,
    '\n': String.raw`\n`,
    '\t': String.raw`\t`,
};

/** `text` with each carriage return, line feed and tab inside a string written as its escape. */
export function repaired(text: string): string {
    let written = '';
    let inside = false;
    let escaped = false;
    for (const char of text) {
        let escape: string | undefined;
        if (!inside) {
            inside = char === '"';
        } else if (escaped) {
            escaped = false;
        } else if (char === '\\') {
            escaped = true;
        } else if (char === '"') {
            inside = false;
        } else {
            escape = ESCAPES[char];
        }
        written += escape ?? char;
    }
    return written;
}
