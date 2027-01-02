// JSON that somebody else wrote, an issuer, a token's sender or a vendor, read as the Rust crates
// read it with serde_json, so that a key set, a header, a token's claims and a subscription get the
// same answer in every language.

import { textOf, wellFormed } from './text.ts';

/** The most lists and objects one value may be nested in, as serde_json reads JSON. */
export const JSON_DEPTH = 127;

/**
 * Half of a character, which the other half does not follow or precede: read by code points, a
 * pair is one character, and only a half alone is a surrogate.
 */
const HALF = /\p{Cs}/u;

/** Thrown where the text is no JSON as serde_json reads it, and caught before it leaves. */
class Refused extends Error {}

/** Ends the reading of a text that is no JSON as serde_json reads it. */
function refuse(): never {
    throw new Refused();
}

/**
 * The value `json` holds, in a list of one, or nothing where it is no JSON as serde_json reads it.
 *
 * `JSON.parse` would take half a character escaped in a string or a name, a number past the
 * largest there is as infinite, and lists and objects nested to any depth, where serde_json refuses
 * each; so the text is read here, in one pass that builds the value, and each is refused where it
 * is met, as is a value nested in more than {@link JSON_DEPTH} lists and objects. Of a name written
 * twice in an object, the last value is kept, as both keep it, and the values before it are read
 * as strictly as the one that is kept, as serde_json reads them.
 *
 * The text is read as its UTF-8, as every implementation reads one: bytes that are no UTF-8 are
 * refused, as serde_json refuses them, and half a character a string holds as itself, which no
 * UTF-8 can, is read as U+FFFD.
 *
 * Where `exact` is set, a number is read by how it is written, as serde_json reads it: one written
 * as an integer, with no fraction and no exponent, is handed over as a `bigint` of its exact value,
 * and every other number, `1.0`, `1e3` and `-0` among them, as a `number`, which serde_json reads
 * as no integer. A reader of an integer takes a `bigint` alone, within the range of the type the
 * Rust crate reads it as, so that neither `1.0` nor a number past 2⁵³ reads otherwise than there.
 */
export function jsonTree(json: string | Uint8Array, exact = false): [unknown] | undefined {
    const text = textIn(json);
    return text === undefined ? undefined : treeOf(text, exact, false);
}

/** The text `json` is, with half a character it holds as itself read as U+FFFD. */
function textIn(json: string | Uint8Array): string | undefined {
    return typeof json === 'string' ? wellFormed(json) : textOf(json);
}

/**
 * The value `text` holds, in a list of one, read as {@link jsonTree} reads it, or nothing where it
 * is no JSON, or, where `unique` is set, where an object in it names a member twice.
 */
function treeOf(text: string, exact: boolean, unique: boolean): [unknown] | undefined {
    try {
        const reader = new Reader(text, exact, unique);
        const value = reader.value(0);
        reader.end();
        return [value];
    } catch {
        return undefined;
    }
}

/** A number written as an integer, as serde_json reads one: `-0` is a float there. */
const INTEGER = /^(?:0|-?[1-9]\d*)$/u;

/** A number as JSON writes one, read from where the reader is. */
const NUMBER = /-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/y;

/** The four hexadecimal digits of a `\u` escape, in the four characters at most after it. */
const HEX = /[\dA-Fa-f]{4}/u;

/** The character each escape but `\u` stands for, by the character after its backslash. */
const ESCAPES: ReadonlyMap<string, string> = new Map([
    ['"', '"'],
    ['\\', '\\'],
    ['/', '/'],
    ['b', '\b'],
    ['f', '\f'],
    ['n', '\n'],
    ['r', '\r'],
    ['t', '\t'],
]);

/** The words JSON writes a value as, and the values they are. */
const LITERALS: readonly (readonly [string, unknown])[] = [
    ['true', true],
    ['false', false],
    ['null', null],
];

/** The characters JSON reads as space between its tokens. */
const SPACE: ReadonlySet<string> = new Set([' ', '\t', '\n', '\r']);

/**
 * A reader of one JSON text, a character at a time from its start to its end. It builds the value
 * as it reads, and refuses what serde_json refuses where it meets it, so the text is read once and
 * copied no more than its strings are.
 */
class Reader {
    readonly #text: string;
    readonly #exact: boolean;
    readonly #unique: boolean;
    #at = 0;

    constructor(text: string, exact: boolean, unique: boolean) {
        this.#text = text;
        this.#exact = exact;
        this.#unique = unique;
    }

    /** The value that starts here, within `depth` lists and objects. */
    value(depth: number): unknown {
        this.#space();
        const character = this.#text.charAt(this.#at);
        if (character === '{' || character === '[') {
            if (depth >= JSON_DEPTH) {
                refuse();
            }
            this.#at++;
            return character === '{' ? this.#object(depth + 1) : this.#list(depth + 1);
        }
        if (character === '"') {
            return this.#string();
        }
        for (const [word, meant] of LITERALS) {
            if (this.#text.startsWith(word, this.#at)) {
                this.#at += word.length;
                return meant;
            }
        }
        return this.#number();
    }

    /** Ends the reading: nothing but space may follow the value. */
    end(): void {
        this.#space();
        if (this.#at < this.#text.length) {
            refuse();
        }
    }

    /** The members of the object opened before here, the `depth`th, up to its end. */
    #object(depth: number): Record<string, unknown> {
        const members: Record<string, unknown> = {};
        this.#space();
        if (this.#taken('}')) {
            return members;
        }
        do {
            this.#space();
            if (this.#text.charAt(this.#at) !== '"') {
                refuse();
            }
            const name = this.#string();
            this.#space();
            if (!this.#taken(':')) {
                refuse();
            }
            const value = this.value(depth);
            if (this.#unique && Object.hasOwn(members, name)) {
                refuse();
            }
            // Defined, not set: a member named `__proto__` is a member, as `JSON.parse` makes it.
            Object.defineProperty(members, name, {
                value,
                writable: true,
                enumerable: true,
                configurable: true,
            });
            this.#space();
        } while (this.#taken(','));
        if (!this.#taken('}')) {
            refuse();
        }
        return members;
    }

    /** The items of the list opened before here, the `depth`th, up to its end. */
    #list(depth: number): unknown[] {
        const items: unknown[] = [];
        this.#space();
        if (this.#taken(']')) {
            return items;
        }
        do {
            items.push(this.value(depth));
            this.#space();
        } while (this.#taken(','));
        if (!this.#taken(']')) {
            refuse();
        }
        return items;
    }

    /** The string whose quote is here, refused where it holds half a character. */
    #string(): string {
        let value = '';
        this.#at++;
        let start = this.#at;
        for (
            let character = this.#text.charAt(this.#at);
            character !== '"';
            character = this.#text.charAt(this.#at)
        ) {
            // Past the end of the text is the empty string, which sorts before a space as a control
            // character does: neither may be in a string.
            if (character < ' ') {
                refuse();
            }
            if (character === '\\') {
                value += this.#text.slice(start, this.#at) + this.#escape();
                start = this.#at;
            } else {
                this.#at++;
            }
        }
        value += this.#text.slice(start, this.#at);
        this.#at++;
        if (HALF.test(value)) {
            refuse();
        }
        return value;
    }

    /** The character the escape whose backslash is here stands for. */
    #escape(): string {
        const after = this.#text.charAt(this.#at + 1);
        if (after === 'u') {
            const hex = this.#text.slice(this.#at + 2, this.#at + 6);
            if (!HEX.test(hex)) {
                refuse();
            }
            this.#at += 6;
            return String.fromCodePoint(Number.parseInt(hex, 16));
        }
        const meant = ESCAPES.get(after);
        if (meant === undefined) {
            refuse();
        }
        this.#at += 2;
        return meant;
    }

    /**
     * The number written here, refused where it is past the largest there is, and a `bigint` where
     * the reader is exact and it is written as an integer.
     */
    #number(): number | bigint {
        NUMBER.lastIndex = this.#at;
        const source = NUMBER.exec(this.#text)?.[0];
        if (source === undefined) {
            refuse();
        }
        this.#at += source.length;
        const value = Number(source);
        if (!Number.isFinite(value)) {
            refuse();
        }
        return this.#exact && INTEGER.test(source) ? BigInt(source) : value;
    }

    /** Whether `character` is here, which is then read past. */
    #taken(character: string): boolean {
        if (this.#text.charAt(this.#at) !== character) {
            return false;
        }
        this.#at++;
        return true;
    }

    /** Reads past the space here. */
    #space(): void {
        while (SPACE.has(this.#text.charAt(this.#at))) {
            this.#at++;
        }
    }
}

/**
 * The object `json` holds, read as {@link jsonTree} reads it, `exact` or not, or nothing where it
 * holds another value or none.
 */
export function jsonObject(
    json: string | Uint8Array,
    exact = false,
): Readonly<Record<string, unknown>> | undefined {
    return jsonMembers(jsonTree(json, exact)?.[0]);
}

/**
 * The object `json` holds, read as {@link jsonTree} reads it, `exact` or not, or nothing where it
 * holds another value or none, or where an object in it, at any depth, names a member twice: of
 * two values one reader keeps the last and another the first, so such a one says two things.
 */
export function jsonUnique(
    json: string | Uint8Array,
    exact = false,
): Readonly<Record<string, unknown>> | undefined {
    const text = textIn(json);
    return text === undefined ? undefined : jsonMembers(treeOf(text, exact, true)?.[0]);
}

/** `value` as the members of a JSON object, where it is one: not `null`, and not a list. */
export function jsonMembers(value: unknown): Readonly<Record<string, unknown>> | undefined {
    return typeof value === 'object' && value !== null && !Array.isArray(value)
        ? (value as Record<string, unknown>)
        : undefined;
}

/**
 * Whether `value` is a list: `Array.isArray`, which does not narrow a union that holds a read-only
 * list to the list it holds, as this does.
 */
export function isList(value: unknown): value is readonly unknown[] {
    return Array.isArray(value);
}
