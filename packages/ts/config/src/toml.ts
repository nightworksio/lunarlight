// Where a TOML reader's refusal is: the key path of the setting at the byte it names, and what is
// wrong, as its message says, as the Rust crate reads them.
//
// The key path is found by reading the file's structure up to that byte as a TOML reader's lexer
// reads it, without reading a value: the table each header opens, an array of tables counted item
// by item, the keys of each line, the items of each array and the entries of each inline table.
// The file is read as its UTF-8, so every byte is where the Rust crate and the reader count it.

import { type Bytes, lossy, utf8 } from '@nightworksio/lunarlight-bytes';

/**
 * What a TOML reader refused a file for, by the name it has in every language: `toml` for the
 * reader's own words, its syntax among them, or a check of the program's that serde has no word for;
 * `duplicate_key`, which TOML refuses; and serde's `unknown_field`, `missing_field`,
 * `duplicate_field`, `invalid_type`, `invalid_value`, `invalid_length` and `unknown_variant`.
 */
export type TomlReason =
    | 'toml'
    | 'duplicate_key'
    | 'unknown_field'
    | 'missing_field'
    | 'duplicate_field'
    | 'invalid_type'
    | 'invalid_value'
    | 'invalid_length'
    | 'unknown_variant';

/** The first words of each message a reason is told by, as serde and the TOML readers write them. */
const SAID: readonly (readonly [string, TomlReason])[] = [
    ['duplicate key', 'duplicate_key'],
    ['unknown field `', 'unknown_field'],
    ['missing field `', 'missing_field'],
    ['duplicate field `', 'duplicate_field'],
    ['invalid type: ', 'invalid_type'],
    ['invalid value: ', 'invalid_value'],
    ['invalid length ', 'invalid_length'],
    ['unknown variant `', 'unknown_variant'],
];

/** What each reason means. */
export const TOML_SAYS: Readonly<Record<TomlReason, string>> = {
    toml: 'the TOML reader refuses the file',
    duplicate_key: 'a key is written twice',
    unknown_field: 'a setting is not one that is read',
    missing_field: 'a setting that is needed is missing',
    duplicate_field: 'a setting is given twice',
    invalid_type: 'a value is not of the type its setting takes',
    invalid_value: 'a value is not one its setting takes',
    invalid_length: 'a value holds more or fewer items than its setting takes',
    unknown_variant: 'a value is not one of the names its setting takes',
};

/**
 * The reason a reader's `message` says. A syntax error reads `invalid value` with no `:` after it,
 * so serde's is told by the colon.
 */
export function tomlReason(message: string): TomlReason {
    return SAID.find(([first]) => message.startsWith(first))?.[1] ?? 'toml';
}

/** The key the message of a `missing_field` names, as serde writes it. */
export function missingKey(message: string): string | undefined {
    const first = 'missing field `';
    return message.startsWith(first) && message.endsWith('`') && message.length > first.length
        ? message.slice(first.length, -1)
        : undefined;
}

/** The bytes a TOML reader's lexer ends a bare key and any other word at. */
const TOKEN_ENDS = new Set(Array.from('.=,[]{} \t#\r\n', (character) => character.charCodeAt(0)));

const [QUOTE, APOSTROPHE, BACKSLASH, DOT, EQUALS, COMMA, NEWLINE, SPACE, TAB, HASH, RETURN] =
    Array.from('"\'\\.=,\n \t#\r', (character) => character.charCodeAt(0)) as [
        number,
        number,
        number,
        number,
        number,
        number,
        number,
        number,
        number,
        number,
        number,
    ];
const [OPEN_ARRAY, CLOSE_ARRAY, OPEN_TABLE, CLOSE_TABLE] = [0x5b, 0x5d, 0x7b, 0x7d];

/**
 * Whether `byte` starts a word a TOML reader's lexer reads as one, a bare key or a value that is no
 * string: neither what ends one nor a quote, which starts a string.
 */
function startsWord(byte: number): boolean {
    return !TOKEN_ENDS.has(byte) && byte !== QUOTE && byte !== APOSTROPHE;
}

/** Whether `byte` starts a value: a string, an array, an inline table, or a word, a `.` among them. */
function startsValue(byte: number): boolean {
    return (
        byte === QUOTE ||
        byte === APOSTROPHE ||
        byte === OPEN_ARRAY ||
        byte === OPEN_TABLE ||
        byte === DOT ||
        startsWord(byte)
    );
}

/** One key of a dotted key, and the byte it starts at. */
interface Step {
    readonly key: string;
    readonly start: number;
}

/** How many of `steps` lead to the byte `at`: up to the one it is in, or the one before it. */
function through(steps: readonly Step[], at: number): number {
    let count = 0;
    for (const step of steps) {
        if (step.start > at) {
            break;
        }
        count += 1;
    }
    return Math.min(Math.max(count, 1), steps.length);
}

/** A table a header opens or passes through, or an array of them, each item a table of its own. */
interface Node {
    readonly keys: Map<string, Node>;
    items: Node[] | undefined;
}

function node(): Node {
    return { keys: new Map(), items: undefined };
}

/**
 * The path of the table a header of `steps` opens in the tables under `root`, `array` where it is
 * `[[…]]`, with the length of that path after each step: a step that is an array of tables is
 * followed by the index of its last item, and the last step of `[[…]]` adds an item.
 */
function opened(root: Node, steps: readonly Step[], array: boolean): [string[], number[]] {
    const path: string[] = [];
    const lengths: number[] = [];
    let at = root;
    steps.forEach((step, index) => {
        let child = at.keys.get(step.key);
        if (child === undefined) {
            child = node();
            at.keys.set(step.key, child);
        }
        path.push(step.key);
        at = child;
        if (array && index + 1 === steps.length) {
            (child.items ??= []).push(node());
        }
        const items = child.items ?? [];
        const last = items.at(-1);
        if (last !== undefined) {
            path.push(String(items.length - 1));
            at = last;
        }
        lengths.push(path.length);
    });
    return [path, lengths];
}

/**
 * An array or an inline table a value is read in, with the length of its own path, which is the
 * start of the path being read; an array with how many values it holds so far.
 */
type Frame =
    | { readonly array: true; readonly depth: number; items: number }
    | { readonly array: false; readonly depth: number };

/** A reader of a TOML file's structure, up to the byte asked about. */
class Scan {
    readonly #bytes: Bytes;
    readonly #at: number;
    /** The next byte to read. */
    i = 0;

    constructor(bytes: Bytes, at: number) {
        this.#bytes = bytes;
        this.#at = at;
    }

    get at(): number {
        return this.#at;
    }

    byte(ahead = 0): number | undefined {
        return this.#bytes[this.i + ahead];
    }

    advance(by: number): void {
        this.i = Math.min(this.i + by, this.#bytes.length);
    }

    /**
     * Whether what was read holds the byte asked about: it is behind the cursor, or the cursor is at
     * the end of the text, where a byte past it is taken to be.
     */
    passed(): boolean {
        return this.#at < this.i || this.i >= this.#bytes.length;
    }

    /** Past the spaces and tabs at the cursor. */
    spaces(): void {
        while (this.byte() === SPACE || this.byte() === TAB) {
            this.advance(1);
        }
    }

    /** Past the white space, the line ends and the comments at the cursor. */
    blank(): void {
        for (;;) {
            const byte = this.byte();
            if (byte === SPACE || byte === TAB || byte === RETURN || byte === NEWLINE) {
                this.advance(1);
            } else if (byte === HASH) {
                while (this.byte() !== undefined && this.byte() !== NEWLINE) {
                    this.advance(1);
                }
            } else {
                return;
            }
        }
    }

    /** Past the rest of the line, its line end among it. Whether there was one. */
    line(): boolean {
        for (let byte = this.byte(); byte !== undefined; byte = this.byte()) {
            this.advance(1);
            if (byte === NEWLINE) {
                return true;
            }
        }
        return false;
    }

    /** Past a word: up to a byte that ends one. */
    word(): void {
        for (
            let byte = this.byte();
            byte !== undefined && !TOKEN_ENDS.has(byte);
            byte = this.byte()
        ) {
            this.advance(1);
        }
    }

    /**
     * Past the string at the cursor, which `quote`, a `"` or a `'`, opens, as a TOML reader's lexer reads one: to
     * its closing quotes, or, where nothing closes it, up to its line end, or to the end of the text
     * for one of several lines. A `\` in a basic string escapes a `\` or a `"` after it. Answers
     * where what is between the quotes starts and ends.
     */
    string(quote: number): [number, number] {
        const triple = this.byte(1) === quote && this.byte(2) === quote;
        const opens = triple ? 3 : 1;
        this.advance(opens);
        const start = this.i;
        for (;;) {
            const byte = this.byte();
            if (byte === undefined || (byte === NEWLINE && !triple)) {
                return [start, this.i];
            }
            // A `\` passes a `\` or a `"` after it: in a basic string an escape, and in a literal
            // one neither ends the string, so passing it is the same as reading it.
            if (byte === BACKSLASH) {
                this.advance(1);
                if (this.byte() === BACKSLASH || this.byte() === QUOTE) {
                    this.advance(1);
                }
            } else if (
                byte === quote &&
                (!triple || (this.byte(1) === quote && this.byte(2) === quote))
            ) {
                let end = this.i;
                this.advance(opens);
                // Up to two quotes more close a string of several lines, its last characters.
                for (let more = 0; more < 2; more += 1) {
                    if (triple && this.byte() === quote) {
                        this.advance(1);
                        end += 1;
                    }
                }
                return [start, end];
            } else {
                this.advance(1);
            }
        }
    }

    /**
     * The keys of a dotted key at the cursor, each with the byte it starts at: bare, or in quotes, a
     * basic one's escapes read as a reader reads them. None where the cursor is at no key. The
     * cursor is left past the spaces after them.
     */
    keys(): Step[] {
        const steps: Step[] = [];
        for (;;) {
            this.spaces();
            const start = this.i;
            const byte = this.byte();
            let key: string;
            if (byte === QUOTE || byte === APOSTROPHE) {
                const [from, to] = this.string(byte);
                const written = lossy(this.#bytes.subarray(from, to));
                key = byte === QUOTE ? unescaped(written) : written;
            } else if (byte !== undefined && startsWord(byte)) {
                this.word();
                key = lossy(this.#bytes.subarray(start, this.i));
            } else {
                return steps;
            }
            steps.push({ key, start });
            this.spaces();
            if (this.byte() !== DOT) {
                return steps;
            }
            this.advance(1);
        }
    }

    /**
     * Past a value that is no string and no collection, as a reader joins one: words and dots, and
     * a word after a space, as a date's time is. A byte that starts no value is passed alone: each
     * of them is ASCII, a byte that ends a word or a quote.
     */
    scalar(): void {
        const start = this.i;
        for (let byte = this.byte(); byte !== undefined; byte = this.byte()) {
            if (byte === DOT) {
                this.advance(1);
            } else if (startsWord(byte)) {
                this.word();
            } else {
                // A word after spaces is the value's too; any other byte, a space before anything
                // else among them, ends it.
                let after = this.i;
                while (this.#bytes[after] === SPACE || this.#bytes[after] === TAB) {
                    after += 1;
                }
                const next = this.#bytes[after];
                if (next === undefined || !startsWord(next)) {
                    break;
                }
                this.i = after;
            }
        }
        if (this.i === start) {
            this.advance(1);
        }
    }

    /**
     * The path of the byte asked about where the value at the cursor, whose path is `path`, holds
     * it, or nothing where the value ends before it. The arrays and inline tables within are read on
     * a stack of their own, so a file nested deep is read in as much memory as its text and no more
     * of the call stack.
     */
    value(path: readonly string[]): string[] | undefined {
        const frames: Frame[] = [];
        const here = [...path];
        for (;;) {
            const byte = this.byte();
            if (byte === OPEN_ARRAY || byte === OPEN_TABLE) {
                // Where the bracket holds the byte asked about, the next of the frame it opens
                // finds it, at the frame's path.
                this.advance(1);
                frames.push(
                    byte === OPEN_ARRAY
                        ? { array: true, depth: here.length, items: 0 }
                        : { array: false, depth: here.length },
                );
            } else {
                if (byte === QUOTE || byte === APOSTROPHE) {
                    this.string(byte);
                } else {
                    this.scalar();
                }
                if (this.passed()) {
                    return here;
                }
            }
            const next = this.next(frames, here);
            // Stryker disable next-line ConditionalExpression,BlockStatement: what was read holds the byte asked about from here on, so a value read on is passed at once and leaves the path as it is; this returns it where it is found.
            if (next === 'found') {
                return here;
            }
            if (next === 'closed') {
                return undefined;
            }
        }
    }

    /**
     * What comes after a value in the innermost of `frames`: the next value, past the brackets that
     * close frames on the way; the byte asked about, where it is passed first; or the end of the
     * last frame. `here` is left the path of the value or of the byte.
     */
    next(frames: Frame[], here: string[]): 'found' | 'value' | 'closed' {
        for (let frame = frames.at(-1); frame !== undefined; frame = frames.at(-1)) {
            here.length = frame.depth;
            this.blank();
            if (this.passed()) {
                return 'found';
            }
            const byte = this.byte();
            const closes = frame.array ? CLOSE_ARRAY : CLOSE_TABLE;
            if (byte === closes || byte === COMMA) {
                this.advance(1);
                if (this.passed()) {
                    return 'found';
                }
                if (byte === closes) {
                    frames.pop();
                }
            } else if (frame.array) {
                // Each value is the array's next item, with a comma before it or none, as the
                // author counts them.
                here.push(String(frame.items));
                frame.items += 1;
                return 'value';
            } else {
                const entry = this.entry(here);
                if (entry !== undefined) {
                    return entry;
                }
            }
        }
        return 'closed';
    }

    /**
     * An entry of an inline table at the cursor, its keys added to `here`: the byte asked about, the
     * entry's value, or nothing where what follows is the table's.
     */
    entry(here: string[]): 'found' | 'value' | undefined {
        const steps = this.keys();
        if (this.passed()) {
            here.push(...steps.slice(0, through(steps, this.at)).map((step) => step.key));
            return 'found';
        }
        if (steps.length === 0 && this.byte() !== EQUALS) {
            // What no reader takes as a key is the table's: an ASCII byte, as a key starts at any
            // other.
            this.advance(1);
            return this.passed() ? 'found' : undefined;
        }
        here.push(...steps.map((step) => step.key));
        if (this.byte() === EQUALS) {
            this.advance(1);
            this.spaces();
            if (this.passed()) {
                return 'found';
            }
        }
        const byte = this.byte();
        return byte !== undefined && startsValue(byte) ? 'value' : undefined;
    }
}

/** `table`'s path, then each of `steps`. */
function joined(table: readonly string[], steps: readonly Step[]): string[] {
    return [...table, ...steps.map((step) => step.key)];
}

/**
 * The key path of the setting at byte `at` of the UTF-8 of the TOML `text`, as `ConfigError.toml`
 * names one: empty for a byte of the file's own table.
 */
export function tomlPath(text: string, at: number): string[] {
    const bytes = utf8(text);
    const scan = new Scan(bytes, at);
    // A reader skips the byte order mark a file may start with.
    if (text.startsWith('\uFEFF')) {
        scan.advance(3);
    }
    const root = node();
    let table: string[] = [];
    for (;;) {
        scan.blank();
        if (scan.passed()) {
            return table;
        }
        const start = scan.i;
        if (scan.byte() === OPEN_ARRAY) {
            const array = scan.byte(1) === OPEN_ARRAY;
            scan.advance(array ? 2 : 1);
            const steps = scan.keys();
            const [path, lengths] = opened(root, steps, array);
            if (!scan.line() || at < scan.i) {
                // A bracket is the whole table's, and a key the table it names.
                if (at < (steps[0]?.start ?? start)) {
                    return path;
                }
                return path.slice(0, lengths[through(steps, at) - 1] ?? path.length);
            }
            table = path;
            continue;
        }
        const steps = scan.keys();
        if (scan.passed()) {
            return joined(table, steps.slice(0, through(steps, at)));
        }
        const setting = joined(table, steps);
        if (scan.byte() === EQUALS) {
            scan.advance(1);
            scan.spaces();
            const byte = scan.byte();
            const found = byte !== undefined && startsValue(byte) ? scan.value(setting) : undefined;
            if (found !== undefined) {
                return found;
            }
        }
        // What is left of the line, a comment or what no reader takes, is the setting's, its line
        // end with it, and so is the end of a text whose last line has none.
        if (!scan.line() || at < scan.i) {
            return setting;
        }
    }
}

/** The escapes of a basic string that stand for one character, and what each stands for. */
const ESCAPES = {
    b: '\b',
    e: '\u001b',
    f: '\f',
    n: '\n',
    r: '\r',
    t: '\t',
    '\\': '\\',
    '"': '"',
} as const;

/**
 * An escape of a basic string: one of `ESCAPES`, or a code, `\x`, `\u` or `\U` and as many of its
 * two, four or eight hexadecimal digits as are there.
 */
const ESCAPE = /\\(?:([befnrt"\\])|(x[0-9A-Fa-f]{0,2}|u[0-9A-Fa-f]{0,4}|U[0-9A-Fa-f]{0,8}))/gu;

/**
 * A basic string's text, its escapes read as a TOML reader reads them: a `\` before what escapes
 * nothing is kept, with what follows it read as itself, and a code too short or of no character is
 * U+FFFD.
 */
function unescaped(written: string): string {
    return written.replace(ESCAPE, (_escape: string, single?: string, code?: string) =>
        single === undefined ? coded(String(code)) : ESCAPES[single as keyof typeof ESCAPES],
    );
}

/** The character of a code, its letter then its digits: U+FFFD where it is short or none's. */
function coded(code: string): string {
    const digits = code.slice(1);
    const needs = code.startsWith('x') ? 2 : code.startsWith('u') ? 4 : 8;
    const value = Number.parseInt(digits, 16);
    const isCharacter =
        digits.length === needs && value <= 0x10ffff && (value < 0xd800 || value > 0xdfff);
    return isCharacter ? String.fromCodePoint(value) : '\uFFFD';
}
