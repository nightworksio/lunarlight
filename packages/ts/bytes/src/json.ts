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

/** Thrown by the reviver at what serde_json refuses, and caught before it leaves. */
class Refused extends Error {}

/**
 * The value `json` holds, in a list of one, or nothing where it is no JSON as serde_json reads it.
 *
 * `JSON.parse` takes half a character escaped in a string or a name, a number past the largest
 * there is as infinite, and lists and objects nested to any depth, where serde_json refuses each;
 * so each is refused here too, and so is a value nested in more than {@link JSON_DEPTH} lists and
 * objects. Of a name written twice in an object, the last value is kept, as both keep it, and the
 * values before it are read as strictly as the one that is kept, as serde_json reads them.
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
    if (text === undefined || membersWritten(text) === undefined) {
        return undefined;
    }
    // Written as lists, an object keeps every name and value it was written with. What this changes
    // within a string is nothing that is refused.
    const lists = text.replaceAll('{', '[').replaceAll('}', ']').replaceAll(':', ',');
    try {
        JSON.parse(lists, refusing);
        return [JSON.parse(text, exact ? exactly : undefined)];
    } catch {
        return undefined;
    }
}

/** The text `json` is, with half a character it holds as itself read as U+FFFD. */
function textIn(json: string | Uint8Array): string | undefined {
    return typeof json === 'string' ? wellFormed(json) : textOf(json);
}

/** The reviver that throws a {@link Refused} at a name or a value serde_json refuses. */
function refusing(_: string, value: unknown): unknown {
    if (
        (typeof value === 'string' && HALF.test(value)) ||
        value === Infinity ||
        value === -Infinity
    ) {
        throw new Refused();
    }
    return value;
}

/**
 * The reviver that reads a number written as an integer as its exact value. Only a number's source
 * is written as one is. Where the engine gives no source, the number stays one, which no reader of
 * an integer takes.
 */
function exactly(_: string, value: unknown, context: Context = {}): unknown {
    const source = String(context.source);
    return INTEGER.test(source) ? BigInt(source) : value;
}

/** What the engine hands a reviver beside a value: the text of a number, a string or a literal. */
interface Context {
    readonly source?: string;
}

/** A number written as an integer, as serde_json reads one: `-0` is a float there. */
const INTEGER = /^(?:0|-?[1-9]\d*)$/u;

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
 * holds another value or none, or where an object in it, at any depth, names a member twice: of two values one
 * reader keeps the last and another the first, so such a one says two things.
 */
export function jsonUnique(
    json: string | Uint8Array,
    exact = false,
): Readonly<Record<string, unknown>> | undefined {
    const text = textIn(json);
    if (text === undefined) {
        return undefined;
    }
    const members = jsonObject(text, exact);
    // Each member is written with one colon outside a string, so where more are written than are
    // kept, one was written twice.
    return membersKept(members) === membersWritten(text) ? members : undefined;
}

/** How many members the objects in `value` hold, its own among them. */
function membersKept(value: unknown): number {
    const members = Object.values(jsonMembers(value) ?? {});
    let kept = members.length;
    for (const held of isList(value) ? value : members) {
        kept += membersKept(held);
    }
    return kept;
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

/**
 * How many members the objects of `text` are written with, which is how many colons are outside of
 * its strings, or nothing where it nests more than {@link JSON_DEPTH} lists and objects. It is
 * walked a character at a time: no character that matters is past ASCII.
 */
function membersWritten(text: string): number | undefined {
    let members = 0;
    let depth = 0;
    let within = false;
    let escaped = false;
    for (const character of text) {
        if (within) {
            // An escaped character is passed over, so an escaped quote ends nothing.
            within = escaped || character !== '"';
            escaped = !escaped && character === '\\';
        } else if (character === '"') {
            within = true;
        } else if (character === ':') {
            members++;
        } else if (character === '[' || character === '{') {
            depth++;
            if (depth > JSON_DEPTH) {
                return undefined;
            }
        } else if (character === ']' || character === '}') {
            depth--;
        }
    }
    return members;
}
