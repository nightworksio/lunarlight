// A document read as JSON, as RFC 8259 defines it, within a depth, with a key written twice
// noticed: the reader `lunarlight-json` is in Rust, and it answers the same.

/** A number, as it is written: what it means is for the member it is read as. */
export class JsonNumber {
    readonly raw: string;

    constructor(raw: string) {
        this.raw = raw;
    }
}

/** An object's members, in the order they are written. */
export type JsonObject = ReadonlyMap<string, Json>;

/** A value of a document. */
export type Json = null | boolean | string | JsonNumber | readonly Json[] | JsonObject;

/** A document that was read, and whether an object of it has a key twice. */
export interface Parsed {
    readonly value: Json;
    readonly repeated: boolean;
}

/** Why a text is no document: it nests too deep, or is not JSON. */
export type Wrong = 'too_deep' | 'not_json';

/** Whether `node` is an object. */
export function isObject(node: Json | undefined): node is JsonObject {
    return node instanceof Map;
}

/** Why the reader stopped. */
class Unread extends Error {
    readonly wrong: Wrong;

    constructor(wrong: Wrong) {
        super(wrong);
        this.wrong = wrong;
    }
}

const SPACE = /[ \t\n\r]*/y;
const NUMBER = /-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?(?!\d)/y;
const PLAIN = /[^"\\\u0000-\u001f]*/y;
const HEX = /^[0-9a-fA-F]{4}$/;
const ESCAPES: Readonly<Record<string, string>> = {
    '"': '"',
    '\\': '\\',
    '/': '/',
    b: '\b',
    f: '\f',
    n: '\n',
    r: '\r',
    t: '\t',
};

/**
 * `text` read as one JSON value, with at most `depth` arrays and objects open at once, or why
 * not. A byte order mark at its start is passed over.
 */
export function parse(text: string, depth: number): Parsed | Wrong {
    const reader = new Reader(text, depth);
    try {
        const value = reader.value(0);
        reader.space();
        if (reader.at < text.length) {
            return 'not_json';
        }
        return { value, repeated: reader.repeated };
    } catch (unread) {
        return (unread as Unread).wrong;
    }
}

class Reader {
    at: number;
    repeated = false;
    readonly #text: string;
    readonly #depth: number;

    constructor(text: string, depth: number) {
        this.#text = text;
        this.#depth = depth;
        this.at = text.startsWith('\ufeff') ? 1 : 0;
    }

    space(): void {
        this.#match(SPACE);
    }

    /** The value here, inside `open` arrays and objects. */
    value(open: number): Json {
        this.space();
        const first = this.#text[this.at];
        if (first === '{' || first === '[') {
            if (open >= this.#depth) {
                throw new Unread('too_deep');
            }
            this.at += 1;
            return first === '{' ? this.#object(open + 1) : this.#array(open + 1);
        }
        if (first === '"') {
            return this.#string();
        }
        const number = this.#match(NUMBER);
        if (number !== undefined) {
            return new JsonNumber(number);
        }
        for (const [word, meant] of [
            ['true', true],
            ['false', false],
            ['null', null],
        ] as const) {
            if (this.#text.startsWith(word, this.at)) {
                this.at += word.length;
                return meant;
            }
        }
        throw new Unread('not_json');
    }

    #object(open: number): JsonObject {
        const members = new Map<string, Json>();
        if (this.#closes('}')) {
            return members;
        }
        do {
            this.space();
            if (this.#text[this.at] !== '"') {
                throw new Unread('not_json');
            }
            const key = this.#string();
            this.space();
            this.#expect(':');
            const value = this.value(open);
            this.repeated ||= members.has(key);
            members.set(key, value);
        } while (this.#next('}'));
        return members;
    }

    #array(open: number): Json[] {
        const items: Json[] = [];
        if (this.#closes(']')) {
            return items;
        }
        do {
            items.push(this.value(open));
        } while (this.#next(']'));
        return items;
    }

    /** Whether the bracket `close` follows at once, which it passes. */
    #closes(close: string): boolean {
        this.space();
        const closes = this.#text[this.at] === close;
        this.at += Number(closes);
        return closes;
    }

    /** Whether a comma follows, or else the bracket `close`, each of which it passes. */
    #next(close: string): boolean {
        this.space();
        const byte = this.#text[this.at];
        if (byte === ',' || byte === close) {
            this.at += 1;
            return byte === ',';
        }
        throw new Unread('not_json');
    }

    #expect(character: string): void {
        if (this.#text[this.at] !== character) {
            throw new Unread('not_json');
        }
        this.at += 1;
    }

    /** The string whose opening quote is here. */
    #string(): string {
        this.at += 1;
        let said = '';
        for (;;) {
            said += this.#match(PLAIN) ?? '';
            const byte = this.#text[this.at];
            this.at += 1;
            if (byte === '"') {
                return said;
            }
            if (byte !== '\\') {
                // A control character, or the end of the text.
                throw new Unread('not_json');
            }
            said += this.#escape();
        }
    }

    /** The character the escape after a backslash stands for. */
    #escape(): string {
        const kind = this.#text[this.at] ?? '';
        this.at += 1;
        const plain = ESCAPES[kind];
        if (plain !== undefined) {
            return plain;
        }
        const high = kind === 'u' ? this.#hex() : -1;
        if (high >= 0xd800 && high < 0xdc00) {
            this.#expect('\\');
            this.#expect('u');
            const low = this.#hex();
            if (low >= 0xdc00 && low < 0xe000) {
                return String.fromCharCode(high, low);
            }
        } else if (high >= 0 && (high < 0xdc00 || high >= 0xe000)) {
            return String.fromCharCode(high);
        }
        // Another escape, or half of a character.
        throw new Unread('not_json');
    }

    #hex(): number {
        const digits = this.#text.slice(this.at, this.at + 4);
        if (!HEX.test(digits)) {
            throw new Unread('not_json');
        }
        this.at += 4;
        return parseInt(digits, 16);
    }

    #match(pattern: RegExp): string | undefined {
        pattern.lastIndex = this.at;
        const found = pattern.exec(this.#text)?.[0];
        this.at = found === undefined ? this.at : this.at + found.length;
        return found;
    }
}
