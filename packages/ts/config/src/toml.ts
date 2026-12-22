// Where a TOML reader's refusal is: the key path of the setting at the byte it names, and what is
// wrong, as its message says, as the Rust crate reads them.
//
// The key path is found by reading the file's structure up to that byte as a TOML reader's lexer
// reads it, without reading a value: the table each header opens, an array of tables counted item
// by item, the keys of each line, the items of each array and the entries of each inline table.
// The file is read as its UTF-8, so every byte is where the Rust crate and the reader count it.
//
// A program also refuses a setting after the reader took it, by a check of its own, and knows it by
// its key path. The place is found the other way, from the path to the byte the setting is written
// at, by the same reading: each step of the path being read is pushed with the byte it starts at,
// and the first byte the whole path is pushed at is the setting's place.

import { type Bytes, lossy, utf8 } from '@nightworksio/lunarlight-bytes';

/**
 * What a TOML reader refused a file for, by the name it has in every language: `toml` for the
 * reader's own words, its syntax among them, or a check of the program's that serde has no word for;
 * `duplicate_key`, which TOML refuses; serde's `unknown_field`, `missing_field`,
 * `duplicate_field`, `invalid_type`, `invalid_value`, `invalid_length` and `unknown_variant`; and
 * `refused_setting`, a program's own check of a setting it names by its key path, which no message
 * is read as.
 */
export type TomlReason =
    | 'toml'
    | 'refused_setting'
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
    refused_setting: 'the program refuses the setting',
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
 * How the file's author puts each reason right, in one short sentence shown beside it. Like the
 * reason it quotes nothing of the file, nor of the reader's message, which may quote a value.
 */
export const TOML_FIXES: Readonly<Record<TomlReason, string>> = {
    toml: 'Correct the file at that place, as TOML writes it.',
    refused_setting: 'Change the setting at that place to one this application takes.',
    duplicate_key: 'Keep one of the two, or move one into the table it belongs in.',
    unknown_field: 'Take the setting out, or correct its name.',
    missing_field: 'Add the setting to the table it belongs in.',
    duplicate_field: 'Keep one of the two.',
    invalid_type: 'Write the value as the type the setting takes, such as text in quotes.',
    invalid_value: 'Write a value the setting takes.',
    invalid_length: 'Give the setting as many items as it takes.',
    unknown_variant: 'Write one of the names the setting takes.',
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
const TOKEN_ENDS = new Set(
    Array.from('.=,[]{} \t#\r\n', (character) => Number(character.codePointAt(0))),
);

const [QUOTE, APOSTROPHE, BACKSLASH, DOT, EQUALS, COMMA, NEWLINE, SPACE, TAB, HASH, RETURN] =
    Array.from('"\'\\.=,\n \t#\r', (character) => Number(character.codePointAt(0))) as [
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
 * string: neither what ends one nor a quote, which starts a string, nor the end of the text.
 */
function startsWord(byte: number | undefined): boolean {
    return byte !== undefined && !TOKEN_ENDS.has(byte) && byte !== QUOTE && byte !== APOSTROPHE;
}

/** Whether `byte` is a space or a tab. */
function space(byte: number): boolean {
    return byte === SPACE || byte === TAB;
}

/** Whether `byte` is any but a line end: what a comment and the rest of a line run over. */
function inLine(byte: number): boolean {
    return byte !== NEWLINE;
}

/** Whether `byte` starts a value: a string, an array, an inline table, or a word, a `.` among them. */
function startsValue(byte: number | undefined): boolean {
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
 * `[[…]]`, pushed onto `trail` in place of what it held, each step at the byte its key starts at;
 * and the length of that path after each step: a step that is an array of tables is followed by
 * the index of its last item, at the same byte, and the last step of `[[…]]` adds an item.
 */
function opened(root: Node, steps: readonly Step[], array: boolean, trail: Trail): number[] {
    trail.truncate(0);
    const lengths: number[] = [];
    let at = root;
    steps.forEach((step, index) => {
        let child = at.keys.get(step.key);
        if (child === undefined) {
            child = node();
            at.keys.set(step.key, child);
        }
        trail.push(step.key, step.start);
        at = child;
        if (array && index + 1 === steps.length) {
            child.items ??= [];
            child.items.push(node());
        }
        const items = child.items ?? [];
        const last = items.at(-1);
        if (last !== undefined) {
            trail.push(String(items.length - 1), step.start);
            at = last;
        }
        lengths.push(trail.steps.length);
    });
    return lengths;
}

/**
 * The key path being read, each step pushed as the reader reaches it: so that a path is held once
 * however many lines a table's header leads, and the steps of each line, each array and each
 * inline table are pushed onto its table's and taken off again.
 *
 * Where a path is sought, the trail counts how many of the steps it holds are the sought path's
 * first, as they are pushed and taken off, and keeps the byte the deepest of them is first pushed
 * at. A step pushed is compared alone, with the one step of the sought path after those counted, so
 * the file is read in the time of its text however deep its paths are.
 */
class Trail {
    readonly steps: string[] = [];
    /** The path sought, where one is: a byte's path is read with none. */
    readonly #sought: readonly string[] | undefined;
    /** How many of the steps held are the first steps of the sought path. */
    #matched = 0;
    /** How many of the sought path's leading steps were found. */
    #depth = 0;
    /** The byte the first of them that deep was pushed at. */
    at = 0;

    constructor(sought?: readonly string[]) {
        this.#sought = sought;
    }

    /**
     * `step`, written at the byte `start`, after the steps held. A path written again keeps its
     * first place.
     */
    push(step: string, start: number): void {
        if (this.#matched === this.steps.length && this.#sought?.[this.#matched] === step) {
            this.#matched += 1;
            if (this.#matched > this.#depth) {
                this.#depth = this.#matched;
                this.at = start;
            }
        }
        this.steps.push(step);
    }

    /** The first `length` steps alone. */
    truncate(length: number): void {
        this.steps.length = length;
        this.#matched = Math.min(this.#matched, length);
    }
}

/**
 * An array or an inline table a value is read in, with the length of its own path, which is the
 * start of the path being read; an array with how many values it holds so far.
 */
type Frame =
    | { readonly array: true; readonly depth: number; items: number }
    | { readonly array: false; readonly depth: number };

/**
 * A reader of a TOML file's structure, up to the byte asked about.
 *
 * Each loop of the reader takes another turn only where the one before read a byte, and a run of
 * bytes of one kind is counted, not read a byte a turn. Every turn reads one byte at least, so this
 * ends no loop early; it bounds each loop by the bytes it reads, so one whose reading goes wrong
 * ends at once rather than turning on the same byte for ever.
 */
class Scan {
    readonly #bytes: Bytes;
    readonly #at: number;
    /** The next byte to read. */
    i: number;
    /** The key path of what is being read. */
    readonly trail: Trail;

    /** A reader of `text` up to the byte `at`, seeking the path `sought` where one is given. */
    constructor(text: string, at: number, sought?: readonly string[]) {
        this.#bytes = utf8(text);
        this.#at = at;
        this.trail = new Trail(sought);
        // A reader skips the byte order mark a file may start with, three bytes of UTF-8.
        this.i = text.startsWith('\uFEFF') ? 3 : 0;
    }

    /** Reads the file up to the byte asked about, the trail left its key path. */
    read(): void {
        const root = node();
        // How many steps of the trail are the table's the last header opened.
        let table = 0;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.blank();
            if (this.passed()) {
                return;
            }
            // A header or a setting that holds the byte asked about, or ends the text, leaves the
            // trail its path, and the next round finds that byte passed.
            if (this.byte() === OPEN_ARRAY) {
                this.header(root);
                table = this.trail.steps.length;
            } else {
                this.setting(table);
            }
        }
    }

    /**
     * Past the header's line at the cursor, the trail left the path of the table it opens in
     * `root`, or, where the header holds the byte asked about, of the table that byte names.
     */
    header(root: Node): void {
        const start = this.i;
        const array = this.byte(1) === OPEN_ARRAY;
        this.advance(array ? 2 : 1);
        const steps = this.keys();
        const lengths = opened(root, steps, array, this.trail);
        this.line();
        // A bracket is the whole table's, and a key the table it names. A byte past the header is
        // in the table of its whole path, which the trail holds.
        if (this.#at >= (steps[0]?.start ?? start)) {
            this.trail.truncate(lengths[through(steps, this.#at) - 1] ?? this.trail.steps.length);
        }
    }

    /**
     * Past the setting at the cursor, in the table whose path is the trail's first `table` steps,
     * the trail left that table's path, or, where the setting's line holds the byte asked about or
     * is the text's last, the path of what holds that byte.
     */
    setting(table: number): void {
        const steps = this.keys();
        for (const step of steps) {
            this.trail.push(step.key, step.start);
        }
        if (this.passed()) {
            this.trail.truncate(table + through(steps, this.#at));
            return;
        }
        if (this.byte() === EQUALS) {
            this.advance(1);
            this.spaces();
            if (startsValue(this.byte())) {
                this.value();
            }
        }
        // What is left of the line, a comment or what no reader takes, is the setting's, its
        // line end with it, and so is the end of a text whose last line has none: a value that
        // ends leaves the trail its setting's path. Where the value held the byte asked about,
        // that byte is behind the cursor, and the trail stays.
        if (this.line() && this.#at >= this.i) {
            this.trail.truncate(table);
        }
    }

    byte(ahead = 0): number | undefined {
        return this.#bytes[this.i + ahead];
    }

    advance(by: number): void {
        this.i = Math.min(this.i + by, this.#bytes.length);
    }

    /**
     * How many bytes from the cursor on `holds` holds for, up to the first it does not: a run read
     * by counting, which ends at the end of the text.
     */
    run(holds: (byte: number) => boolean): number {
        let count = 0;
        for (const byte of this.#bytes.subarray(this.i)) {
            if (!holds(byte)) {
                break;
            }
            count += 1;
        }
        return count;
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
        this.advance(this.run(space));
    }

    /**
     * Past the white space, the line ends and the comments at the cursor: up to a byte that is
     * none of them, where the cursor stays and the loop ends.
     */
    blank(): void {
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const byte = this.byte();
            if (byte === SPACE || byte === TAB || byte === RETURN || byte === NEWLINE) {
                this.advance(1);
            } else if (byte === HASH) {
                this.advance(this.run(inLine));
            }
        }
    }

    /** Past the rest of the line, its line end among it. Whether there was one. */
    line(): boolean {
        this.advance(this.run(inLine));
        const ends = this.byte() === NEWLINE;
        this.advance(1);
        return ends;
    }

    /** Past a word: up to a byte that ends one. */
    word(): void {
        this.advance(this.run((byte) => !TOKEN_ENDS.has(byte)));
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
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const byte = this.byte();
            if (byte === NEWLINE && !triple) {
                break;
            }
            if (byte === BACKSLASH) {
                this.escape();
            } else if (
                byte === quote &&
                (!triple || (this.byte(1) === quote && this.byte(2) === quote))
            ) {
                return [start, this.closed(quote, triple, opens)];
            } else {
                // At the end of the text the cursor stays where it is.
                this.advance(1);
            }
        }
        return [start, this.i];
    }

    /**
     * Past the `\` at the cursor and a `\` or a `"` after it: in a basic string an escape, and in a
     * literal one neither ends the string, so passing it is the same as reading it.
     */
    escape(): void {
        this.advance(1);
        if (this.byte() === BACKSLASH || this.byte() === QUOTE) {
            this.advance(1);
        }
    }

    /**
     * Past the `opens` quotes `quote` at the cursor that close a string, of several lines where
     * `triple`: where what is between the quotes ends.
     */
    closed(quote: number, triple: boolean, opens: number): number {
        let end = this.i;
        this.advance(opens);
        // Up to two quotes more close a string of several lines, its last characters.
        for (let more = 0; more < 2; more += 1) {
            if (triple && this.byte() === quote) {
                this.advance(1);
                end += 1;
            }
        }
        return end;
    }

    /**
     * The keys of a dotted key at the cursor, each with the byte it starts at: bare, or in quotes, a
     * basic one's escapes read as a reader reads them. None where the cursor is at no key. The
     * cursor is left past the spaces after them.
     */
    keys(): Step[] {
        const steps: Step[] = [];
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.spaces();
            const start = this.i;
            const byte = this.byte();
            let key: string;
            if (byte === QUOTE || byte === APOSTROPHE) {
                const [from, to] = this.string(byte);
                const written = lossy(this.#bytes.subarray(from, to));
                key = byte === QUOTE ? unescaped(written) : written;
            } else if (startsWord(byte)) {
                this.word();
                key = lossy(this.#bytes.subarray(start, this.i));
            } else {
                break;
            }
            steps.push({ key, start });
            this.spaces();
            if (this.byte() !== DOT) {
                break;
            }
            this.advance(1);
        }
        return steps;
    }

    /**
     * Past a value that is no string and no collection, as a reader joins one: words and dots, and
     * a word after a space, as a date's time is. A byte that starts no value is passed alone: each
     * of them is ASCII, a byte that ends a word or a quote.
     */
    scalar(): void {
        const start = this.i;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const byte = this.byte();
            if (byte === DOT) {
                this.advance(1);
            } else if (startsWord(byte)) {
                this.word();
            } else {
                // A word after spaces is the value's too; any other byte, a space before anything
                // else among them, ends it.
                const spaces = this.run(space);
                if (!startsWord(this.byte(spaces))) {
                    break;
                }
                this.advance(spaces);
            }
        }
        if (this.i === start) {
            this.advance(1);
        }
    }

    /**
     * Past the value at the cursor, whose path the trail holds: up to the byte asked about where the
     * value holds it, the trail left its path, or to the value's end, the trail left the value's
     * own. The arrays and inline tables within are read on a stack of their own, so a file nested
     * deep is read in as much memory as its text and no more of the call stack.
     */
    value(): void {
        const frames: Frame[] = [];
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const byte = this.byte();
            if (byte === OPEN_ARRAY || byte === OPEN_TABLE) {
                this.advance(1);
                const depth = this.trail.steps.length;
                frames.push(
                    byte === OPEN_ARRAY
                        ? { array: true, depth, items: 0 }
                        : { array: false, depth },
                );
            } else if (byte === QUOTE || byte === APOSTROPHE) {
                this.string(byte);
            } else {
                this.scalar();
            }
            // Once what was read holds the byte asked about, the path is the value's, or that of
            // the frame a bracket opened, and reading stops; `next` stops where what follows a
            // value holds it.
            if (this.passed()) {
                return;
            }
            if (!this.next(frames)) {
                return;
            }
        }
    }

    /**
     * Past what comes after a value in the innermost of `frames`, the brackets that close frames on
     * the way among it, up to the next value, the trail left its path: whether there is one to
     * read. False where the last frame closes first, or where the byte asked about is passed first,
     * the trail left the path of what holds it, and reading stops there.
     */
    next(frames: Frame[]): boolean {
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const frame = frames.at(-1);
            if (frame === undefined) {
                break;
            }
            this.trail.truncate(frame.depth);
            this.blank();
            if (this.passed()) {
                break;
            }
            const byte = this.byte();
            if (byte === (frame.array ? CLOSE_ARRAY : CLOSE_TABLE)) {
                this.advance(1);
                // The bracket that closes a frame is the frame's own.
                if (this.passed()) {
                    break;
                }
                frames.pop();
            } else if (byte === COMMA) {
                this.advance(1);
            } else if (frame.array) {
                // Each value is the array's next item, with a comma before it or none, as the
                // author counts them, and starts here.
                this.trail.push(String(frame.items), this.i);
                frame.items += 1;
                return true;
            } else if (this.entry()) {
                return true;
            }
        }
        return false;
    }

    /**
     * Past the keys of an entry of an inline table at the cursor, pushed onto the trail, and its
     * `=`: whether the reader reads on, to the entry's value or to the byte asked about where it is
     * among them. False where what follows is the table's.
     */
    entry(): boolean {
        const steps = this.keys();
        const depth = this.trail.steps.length;
        for (const step of steps) {
            this.trail.push(step.key, step.start);
        }
        if (this.passed()) {
            this.trail.truncate(depth + through(steps, this.#at));
            return true;
        }
        if (steps.length === 0 && this.byte() !== EQUALS) {
            // What no reader takes as a key is the table's: an ASCII byte, as a key starts at any
            // other.
            this.advance(1);
            return false;
        }
        if (this.byte() === EQUALS) {
            this.advance(1);
            this.spaces();
            if (this.passed()) {
                return true;
            }
        }
        return startsValue(this.byte());
    }
}

/**
 * The key path of the setting at byte `at` of the UTF-8 of the TOML `text`, as `ConfigError.toml`
 * names one: empty for a byte of the file's own table.
 */
export function tomlPath(text: string, at: number): string[] {
    const scan = new Scan(text, at);
    scan.read();
    return scan.trail.steps;
}

/**
 * The byte of the UTF-8 of the TOML `text` the key path `sought` is first written at, or that of
 * the deepest of its leading steps the text writes, as `ConfigError.tomlSetting` places one: the
 * start of the text where it writes none of them. No byte is asked about, so the file is read to
 * its end, which costs no more than reading it once: a place found whole keeps its first byte.
 */
export function tomlPlace(text: string, sought: readonly string[]): number {
    const scan = new Scan(text, Number.POSITIVE_INFINITY, sought);
    scan.read();
    return scan.trail.at;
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
export function unescaped(written: string): string {
    return written.replace(ESCAPE, (_escape: string, single?: string, code?: string) =>
        single === undefined ? coded(String(code)) : ESCAPES[single as keyof typeof ESCAPES],
    );
}

/** How many hex digits each letter of a code takes. */
const DIGITS = { x: 2, u: 4, U: 8 };

/** The character of a code, its letter then its digits: U+FFFD where it is short or none's. */
function coded(code: string): string {
    const digits = code.slice(1);
    const needs = DIGITS[code.charAt(0) as keyof typeof DIGITS];
    const value = Number.parseInt(digits, 16);
    const isCharacter =
        digits.length === needs && value <= 0x10ffff && (value < 0xd800 || value > 0xdfff);
    return isCharacter ? String.fromCodePoint(value) : '\uFFFD';
}
