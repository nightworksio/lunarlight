// The lexer of a TOML file's text, which both of its readers read it with, as the Rust crate's
// lexer reads it: the reader of a file's whole structure, which refuses what a TOML reader refuses,
// and the reader that places a refusal's setting in a file some reader refused, which reads on past
// what the first refuses.
//
// A key, a string, a value that is no string, white space, a comment and a line end are each lexed
// here. Where the two readers read a unit alike the code is one, and a `Mode` says what each does
// where they part: `STRICT` refuses, as a TOML reader does, and `LENIENT` reads on as a TOML
// reader's lexer does, so that the place a refusal names is found in the very text that was
// refused.
//
// The document reads the text by its UTF-16 units and the place-finder by its UTF-8 bytes, as each
// counts its places. Every unit that decides the structure is ASCII, the same number in both, so
// the lexer reads either as `Units`.
//
// Every loop takes another turn only where the one before read a unit, so one whose reading goes
// wrong ends at once rather than turning on the same unit for ever.

import { type Bytes, lossy, utf8 } from '@nightworksio/lunarlight-shared';

import type { TomlReason } from './place.ts';
import { bareKey, control } from './value.ts';

/** Why and where the file is refused: as a reader refuses it, or for nesting past `MOST_DEPTH`. */
export class Refusal extends Error {
    readonly reason: TomlReason | 'too_deep';
    readonly at: number;

    constructor(reason: TomlReason | 'too_deep', at: number) {
        super(reason);
        this.reason = reason;
        this.at = at;
    }
}

/** The refusal of what a TOML reader does not read, at `at`. */
export const refused = (at: number): Refusal => new Refusal('toml', at);

/** What a string or a bare value is written as. */
export type Scalar = 'basic' | 'multi_basic' | 'literal' | 'multi_literal' | 'bare';

/** A key of a dotted key, and where it starts and ends. */
export interface Step {
    readonly key: string;
    readonly start: number;
    readonly end: number;
}

/**
 * A dotted key as it is written: the keys a dot follows, and the last, which none does. There is no
 * last where the text holds no key where one starts, or a dot no key follows.
 */
export interface Keys {
    readonly path: Step[];
    readonly last: Step | undefined;
}

/** The text a cursor reads: its units, each a number, and the text between two places in it. */
export interface Units {
    readonly length: number;
    /** The unit at `at`, or none past the end. */
    readonly unit: (at: number) => number | undefined;
    /** The text from `from` up to `to`. */
    readonly slice: (from: number, to: number) => string;
}

/** The UTF-16 units of `text`, as the document counts its places. */
export function utf16(text: string): Units {
    return {
        length: text.length,
        unit: (at) => (at < text.length ? text.charCodeAt(at) : undefined),
        slice: (from, to) => text.slice(from, to),
    };
}

/** The UTF-8 bytes of `text`, as the place-finder counts its places. */
export function bytesOf(text: string): Units {
    const bytes: Bytes = utf8(text);
    return {
        length: bytes.length,
        unit: (at) => bytes[at],
        slice: (from, to) => lossy(bytes.subarray(from, to)),
    };
}

/** How a reader reads what the two read apart. */
export interface Mode {
    /** Whether a `\r` no `\n` follows is passed as white space. */
    readonly loneReturn: boolean;
    /** Whether `unit` starts a key written without quotes. */
    readonly keyStarts: (unit: number) => boolean;
    /** Whether `unit` is a key's written without quotes, past its first. */
    readonly inKey: (unit: number) => boolean;
    /**
     * Past the key in quotes at the cursor, which `quote`, a `"` or a `'`, opens: where what is
     * between its quotes starts and ends.
     */
    readonly quoted: (cursor: Cursor, quote: number) => [number, number];
    /** Past the comment at the cursor, its `#` among it, up to its line end. */
    readonly comment: (cursor: Cursor) => void;
}

/** The bytes a TOML reader's lexer ends a bare key and any other word at. */
const TOKEN_ENDS = new Set(
    Array.from('.=,[]{} \t#\r\n', (character) => Number(character.codePointAt(0))),
);

const [QUOTE, APOSTROPHE, BACKSLASH, DOT, NEWLINE, SPACE, TAB, HASH, RETURN] = Array.from(
    '"\'\\.\n \t#\r',
    (character) => Number(character.codePointAt(0)),
) as [number, number, number, number, number, number, number, number, number];
const [OPEN_ARRAY, OPEN_TABLE] = [0x5b, 0x7b];

/**
 * Whether `unit` starts a word a TOML reader's lexer reads as one, a bare key or a value that is no
 * string: neither what ends one nor a quote, which starts a string, nor the end of the text.
 */
function startsWord(unit: number | undefined): boolean {
    return unit !== undefined && !TOKEN_ENDS.has(unit) && unit !== QUOTE && unit !== APOSTROPHE;
}

/**
 * Whether `unit` starts a value, as a TOML reader's lexer reads one: a string, an array, an inline
 * table, or a word, a `.` among them.
 */
export function startsValue(unit: number | undefined): boolean {
    return (
        unit === QUOTE ||
        unit === APOSTROPHE ||
        unit === OPEN_ARRAY ||
        unit === OPEN_TABLE ||
        unit === DOT ||
        startsWord(unit)
    );
}

/** Whether `unit` is a space or a tab. */
function space(unit: number): boolean {
    return unit === SPACE || unit === TAB;
}

/** Whether `unit` is any but a line end: what a comment and the rest of a line run over. */
function inLine(unit: number): boolean {
    return unit !== NEWLINE;
}

/** Whether `unit` is a control character no TOML string or comment holds as it is. */
function isControl(unit: number): boolean {
    return control(String.fromCodePoint(unit));
}

/** Whether `unit` may be in a bare value: a boolean's, a number's or a date's. */
function bareValue(unit: number): boolean {
    return /[\w+.:-]/u.test(String.fromCodePoint(unit));
}

/** A control character no TOML string or comment holds as it is: any but the tab, and DEL. */
const CONTROL = /[\0-\b\n-\u001F\u007F]/u;

/** How many hexadecimal digits the code each letter starts has. */
const CODES: Readonly<Record<string, number>> = { x: 2, u: 4, U: 8 };

/** The reading of a file's whole structure, which refuses what a TOML reader refuses. */
export const STRICT: Mode = {
    loneReturn: false,
    keyStarts: (unit) => bareKey(String.fromCodePoint(unit)),
    inKey: (unit) => bareKey(String.fromCodePoint(unit)),
    quoted: (cursor, quote) => (quote === QUOTE ? cursor.basic() : cursor.literal()),
    comment: (cursor) => {
        cursor.comment();
    },
};

/**
 * The reading of a file a reader refused, up to a place asked about, as a TOML reader's lexer
 * reads it: what `STRICT` refuses is passed as the lexer passes it, and nothing is refused.
 */
export const LENIENT: Mode = {
    loneReturn: true,
    keyStarts: startsWord,
    inKey: (unit) => !TOKEN_ENDS.has(unit),
    quoted: (cursor, quote) => cursor.string(quote),
    comment: (cursor) => {
        cursor.advance(cursor.run(inLine));
    },
};

/**
 * A reader's place in the text of a TOML file: the next unit it reads, passed a unit or a run of
 * units at a time, and never past the end.
 */
export class Cursor {
    readonly #units: Units;
    /** The next unit to read. */
    i: number;

    /** A cursor at `start` of `units`. */
    constructor(units: Units, start = 0) {
        this.#units = units;
        this.i = start;
    }

    /** How many units the text has. */
    get length(): number {
        return this.#units.length;
    }

    /** The unit `ahead` of the cursor, or none past the end. */
    unit(ahead = 0): number | undefined {
        return this.#units.unit(this.i + ahead);
    }

    /** The unit `ahead` of the cursor as a character, or none past the end. */
    char(ahead = 0): string {
        const unit = this.unit(ahead);
        return unit === undefined ? '' : String.fromCodePoint(unit);
    }

    /** The text from `from` up to `to`. */
    slice(from: number, to: number): string {
        return this.#units.slice(from, to);
    }

    advance(by: number): void {
        this.i = Math.min(this.i + by, this.#units.length);
    }

    /**
     * How many units from the cursor on `holds` holds for, up to the first it does not: a run read
     * by counting, which ends at the end of the text.
     */
    run(holds: (unit: number) => boolean): number {
        let count = 0;
        let unit = this.unit();
        while (unit !== undefined && holds(unit)) {
            count += 1;
            unit = this.unit(count);
        }
        return count;
    }

    /** Past the spaces and tabs at the cursor. */
    spaces(): void {
        this.advance(this.run(space));
    }

    /**
     * The keys of a dotted key at the cursor, each with where it starts and ends: bare, or in
     * quotes, a basic one's escapes read as a reader reads them. The cursor is left past the spaces
     * after them, or, where a key is missing, at the unit it would start at.
     */
    keys(mode: Mode): Keys {
        const path: Step[] = [];
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.spaces();
            const start = this.i;
            const unit = this.unit();
            let key: string;
            if (unit === QUOTE || unit === APOSTROPHE) {
                const written = this.slice(...mode.quoted(this, unit));
                key = unit === QUOTE ? unescaped(written) : written;
            } else if (unit !== undefined && mode.keyStarts(unit)) {
                this.advance(this.run(mode.inKey));
                key = this.slice(start, this.i);
            } else {
                break;
            }
            const step = { key, start, end: this.i };
            this.spaces();
            if (this.unit() !== DOT) {
                return { path, last: step };
            }
            path.push(step);
            this.advance(1);
        }
        return { path, last: undefined };
    }

    /**
     * Past the white space, the line ends and the comments at the cursor: up to a unit that is none
     * of them, where the cursor stays and the loop ends.
     */
    blank(mode: Mode): void {
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.spaces();
            const unit = this.unit();
            if (unit === HASH) {
                mode.comment(this);
            } else if (unit === RETURN && this.unit(1) === NEWLINE) {
                this.advance(2);
            } else if (unit === NEWLINE || (unit === RETURN && mode.loneReturn)) {
                this.advance(1);
            }
        }
    }

    /** Past what may end a line, a comment among it, and the line end: where the next line starts. */
    end(): number {
        this.spaces();
        if (this.char() === '#') {
            this.comment();
        }
        const character = this.char();
        if (character === '\n' || (character === '\r' && this.char(1) === '\n')) {
            this.advance(character === '\n' ? 1 : 2);
        } else if (character !== '') {
            throw refused(this.i);
        }
        return this.i;
    }

    /**
     * Past a comment, from its `#` up to its line end: one that holds a control character but the
     * tab is refused, a `\r` among them unless a `\n` follows it. The `#` is no control character,
     * so it is read with the rest.
     */
    comment(): void {
        const length = this.run(inLine);
        let body = this.slice(this.i, this.i + length);
        if (this.char(length) === '\n' && body.endsWith('\r')) {
            body = body.slice(0, -1);
        }
        const found = body.search(CONTROL);
        if (found !== -1) {
            throw refused(this.i + found);
        }
        this.advance(length);
    }

    /** Past a string or a bare value at the cursor: what it is written as. */
    scalar(): Scalar {
        const character = this.char();
        const triple = this.char(1) === character && this.char(2) === character;
        if (character === '"') {
            if (triple) {
                this.multiBasic();
                return 'multi_basic';
            }
            this.basic();
            return 'basic';
        }
        if (character === "'") {
            if (triple) {
                this.multiLiteral();
                return 'multi_literal';
            }
            this.literal();
            return 'literal';
        }
        this.bare();
        return 'bare';
    }

    /**
     * Past a bare value: a boolean, or a word a number, a date or a time starts as, and a time
     * after a date and a space.
     */
    bare(): void {
        const start = this.i;
        this.advance(this.run(bareValue));
        const first = this.slice(start, this.i);
        if (!/^(?:true|false|inf|nan)$|^[\d+-]/u.test(first)) {
            throw refused(start);
        }
        if (/^\d{4}-\d{2}-\d{2}$/u.test(first) && this.char() === ' ' && /\d/u.test(this.char(1))) {
            this.advance(1);
            this.advance(this.run(bareValue));
        }
    }

    /** Past a basic string of one line: where what is between its quotes starts and ends. */
    basic(): [number, number] {
        this.advance(1);
        const start = this.i;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.advance(
                this.run((unit) => unit !== QUOTE && unit !== BACKSLASH && !isControl(unit)),
            );
            const character = this.char();
            if (character === '"') {
                this.advance(1);
                return [start, this.i - 1];
            }
            if (character === '\\') {
                this.escape(false);
            }
        }
        throw refused(this.i);
    }

    /** Past a basic string of several lines, its closing quotes and up to two quotes more. */
    multiBasic(): void {
        this.advance(3);
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.advance(
                this.run(
                    (unit) =>
                        unit !== QUOTE &&
                        unit !== BACKSLASH &&
                        (unit === NEWLINE || !isControl(unit)),
                ),
            );
            const character = this.char();
            if (character === '"' && this.closing(QUOTE)) {
                return;
            }
            if (character === '\\') {
                this.escape(true);
            } else if (character === '\r' && this.char(1) === '\n') {
                this.advance(2);
            }
        }
        throw refused(this.i);
    }

    /** Past a literal string of one line: where what is between its quotes starts and ends. */
    literal(): [number, number] {
        this.advance(1);
        const start = this.i;
        this.advance(this.run((unit) => unit !== APOSTROPHE && !isControl(unit)));
        if (this.char() !== "'") {
            throw refused(this.i);
        }
        this.advance(1);
        return [start, this.i - 1];
    }

    /** Past a literal string of several lines, its closing quotes and up to two quotes more. */
    multiLiteral(): void {
        this.advance(3);
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.advance(
                this.run((unit) => unit !== APOSTROPHE && (unit === NEWLINE || !isControl(unit))),
            );
            const character = this.char();
            if (character === "'" && this.closing(APOSTROPHE)) {
                return;
            }
            if (character === '\r' && this.char(1) === '\n') {
                this.advance(2);
            }
        }
        throw refused(this.i);
    }

    /**
     * Past the `quote` at the cursor, in a string of several lines: whether it is the first of the
     * three that close it, which are passed with up to two more before them, the string's last
     * characters.
     */
    closing(quote: number): boolean {
        if (this.unit(1) !== quote || this.unit(2) !== quote) {
            this.advance(1);
            return false;
        }
        this.advance(
            Math.min(
                this.run((unit) => unit === quote),
                5,
            ),
        );
        return true;
    }

    /**
     * Past the escape of a basic string at the cursor: one of TOML's, a code of a character among
     * them, or, in a string of several lines, a `\` that ends its line, with the white space and
     * the line ends after it, a `\r` only where a `\n` follows it.
     */
    escape(multi: boolean): void {
        const at = this.i;
        const letter = this.char(1);
        if (multi && /[ \t\r\n]/u.test(letter)) {
            this.advance(1);
            this.spaces();
            if (this.char() !== '\n' && (this.char() !== '\r' || this.char(1) !== '\n')) {
                throw refused(at);
            }
            // The white space and the line ends after it are the string's to pass, as it may hold
            // them.
            return;
        }
        if (/[btnfre"\\]/u.test(letter)) {
            this.advance(2);
            return;
        }
        // A code is two, four or eight hexadecimal digits of a character, which no surrogate is.
        const digits = CODES[letter] ?? 0;
        const code = this.slice(at + 2, at + 2 + digits);
        const value = Number.parseInt(code, 16);
        // Nothing is no code, as a letter with none has.
        if (
            !/^[\dA-Fa-f]+$/u.test(code) ||
            code.length !== digits ||
            value > 0x10ffff ||
            (value >= 0xd800 && value <= 0xdfff)
        ) {
            throw refused(at);
        }
        this.advance(digits + 2);
    }

    /**
     * Past the rest of the line, its line end among it, as the place-finder reads it. Whether there
     * was one.
     */
    line(): boolean {
        this.advance(this.run(inLine));
        const ends = this.unit() === NEWLINE;
        this.advance(1);
        return ends;
    }

    /** Past a word: up to a unit that ends one. */
    word(): void {
        this.advance(this.run((unit) => !TOKEN_ENDS.has(unit)));
    }

    /**
     * Past the string at the cursor, which `quote`, a `"` or a `'`, opens, as a TOML reader's lexer
     * reads one: to its closing quotes, or, where nothing closes it, up to its line end, or to the
     * end of the text for one of several lines. A `\` in a basic string escapes a `\` or a `"`
     * after it. Answers where what is between the quotes starts and ends.
     */
    string(quote: number): [number, number] {
        const triple = this.unit(1) === quote && this.unit(2) === quote;
        const opens = triple ? 3 : 1;
        this.advance(opens);
        const start = this.i;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const unit = this.unit();
            if (unit === NEWLINE && !triple) {
                break;
            }
            if (unit === BACKSLASH) {
                this.passEscape();
            } else if (
                unit === quote &&
                (!triple || (this.unit(1) === quote && this.unit(2) === quote))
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
    passEscape(): void {
        this.advance(1);
        if (this.unit() === BACKSLASH || this.unit() === QUOTE) {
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
            if (triple && this.unit() === quote) {
                this.advance(1);
                end += 1;
            }
        }
        return end;
    }

    /**
     * Past a value that is no string and no collection, as a reader joins one: words and dots, and
     * a word after a space, as a date's time is. A unit that starts no value is passed alone: each
     * of them is ASCII, a unit that ends a word or a quote.
     */
    words(): void {
        const start = this.i;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const unit = this.unit();
            if (unit === DOT) {
                this.advance(1);
            } else if (startsWord(unit)) {
                this.word();
            } else {
                // A word after spaces is the value's too; any other unit, a space before anything
                // else among them, ends it.
                const spaces = this.run(space);
                if (!startsWord(this.unit(spaces))) {
                    break;
                }
                this.advance(spaces);
            }
        }
        if (this.i === start) {
            this.advance(1);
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
