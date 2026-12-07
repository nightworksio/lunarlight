// An answer's body, read as one JSON value as RFC 8259 defines it, as the Rust crate
// `lunarlight-json` reads it.
//
// `JSON.parse` keeps the last of two members of one name, where another reader keeps the first, so
// an answer that has one means two things; it is read here member by member instead, and refused,
// at any depth.

/** A number of JSON, as it is written: a lifetime of `3600`, `3.5` and `1e3` are three answers. */
export class JsonNumber {
    readonly written: string;

    constructor(written: string) {
        this.written = written;
    }
}

/** An object of JSON: its members by name, each name once. */
export class JsonObject {
    readonly #members: ReadonlyMap<string, unknown>;

    constructor(members: ReadonlyMap<string, unknown>) {
        this.#members = members;
    }

    /**
     * The value of the member `name`, where it has one that is not `null`: a service that writes
     * `null` means it has no value to give.
     */
    member(name: string): unknown {
        return this.#members.get(name) ?? undefined;
    }
}

/** That a text is not JSON, or nests deeper than is read. */
class Wrong extends Error {}

const SIMPLE: Readonly<Record<string, string>> = {
    '"': '"',
    '\\': '\\',
    '/': '/',
    b: '\b',
    f: '\f',
    n: '\n',
    r: '\r',
    t: '\t',
};

const NUMBER = /-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?(?![0-9])/y;

/**
 * The value `text` is, within `deepest` arrays and objects inside each other, in a list so that
 * `null` is told from nothing; or nothing where it is not JSON, deeper, or names a member of an
 * object twice. A byte order mark at its start is passed over. An object is a {@link JsonObject},
 * a number a {@link JsonNumber}, and every other value the value it is.
 */
export function read(text: string, deepest: number): [unknown] | undefined {
    let at = text.startsWith('﻿') ? 1 : 0;

    const space = () => {
        while (at < text.length && ' \t\n\r'.includes(text.charAt(at))) {
            at++;
        }
    };
    const expect = (character: string) => {
        if (text.charAt(at) !== character) {
            throw new Wrong();
        }
        at++;
    };
    const hex = (): number => {
        const digits = text.slice(at, at + 4);
        if (!/^[0-9a-fA-F]{4}$/.test(digits)) {
            throw new Wrong();
        }
        at += 4;
        return Number.parseInt(digits, 16);
    };
    const escape = (): string => {
        const kind = text.charAt(at + 1);
        at += 2;
        const simple = SIMPLE[kind];
        if (simple !== undefined) {
            return simple;
        }
        if (kind !== 'u') {
            throw new Wrong();
        }
        const code = hex();
        if (code >= 0xdc00 && code < 0xe000) {
            throw new Wrong();
        }
        if (code < 0xd800 || code >= 0xdc00) {
            return String.fromCharCode(code);
        }
        if (text.slice(at, at + 2) !== '\\u') {
            throw new Wrong();
        }
        at += 2;
        const low = hex();
        if (low < 0xdc00 || low >= 0xe000) {
            throw new Wrong();
        }
        return String.fromCharCode(code, low);
    };
    const string = (): string => {
        at++;
        let said = '';
        for (;;) {
            const character = text.charAt(at);
            if (character === '"') {
                at++;
                return said;
            }
            if (character === '\\') {
                said += escape();
            } else if (character === '' || character < ' ') {
                throw new Wrong();
            } else {
                said += character;
                at++;
            }
        }
    };
    const number = (): JsonNumber => {
        NUMBER.lastIndex = at;
        const found = NUMBER.exec(text);
        if (found === null) {
            throw new Wrong();
        }
        at += found[0].length;
        return new JsonNumber(found[0]);
    };
    const word = (): boolean | null => {
        for (const [written, value] of [
            ['true', true],
            ['false', false],
            ['null', null],
        ] as const) {
            if (text.startsWith(written, at)) {
                at += written.length;
                return value;
            }
        }
        throw new Wrong();
    };
    const items = (depth: number, close: string, item: () => void) => {
        if (depth > deepest) {
            throw new Wrong();
        }
        at++;
        space();
        if (text.charAt(at) === close) {
            at++;
            return;
        }
        for (;;) {
            item();
            space();
            const next = text.charAt(at);
            if (next !== ',' && next !== close) {
                throw new Wrong();
            }
            at++;
            if (next === close) {
                return;
            }
        }
    };
    const value = (depth: number): unknown => {
        space();
        const first = text.charAt(at);
        if (first === '{') {
            const members = new Map<string, unknown>();
            items(depth + 1, '}', () => {
                space();
                if (text.charAt(at) !== '"') {
                    throw new Wrong();
                }
                const name = string();
                space();
                expect(':');
                if (members.has(name)) {
                    throw new Wrong();
                }
                members.set(name, value(depth + 1));
            });
            return new JsonObject(members);
        }
        if (first === '[') {
            const list: unknown[] = [];
            items(depth + 1, ']', () => list.push(value(depth + 1)));
            return list;
        }
        if (first === '"') {
            return string();
        }
        return first === '-' || (first >= '0' && first <= '9') ? number() : word();
    };

    try {
        const found = value(0);
        space();
        return at === text.length ? [found] : undefined;
    } catch {
        // Nothing else is thrown: the depth is bounded before it could reach the stack's.
        return undefined;
    }
}
