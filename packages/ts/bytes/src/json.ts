// JSON that somebody else wrote, an issuer, a token's sender or a vendor, read as the Rust crates
// read it with serde_json, so that a key set, a header, a token's claims and a subscription get the
// same answer in every language.

import { textOf, wellFormed } from './text.ts';

/** The most lists and objects one value may be nested in, as serde_json reads JSON. */
export const JSON_DEPTH = 127;

/** Half of a character, which the other half does not follow or precede. */
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/u;

/** Thrown by the reviver at what serde_json refuses, and caught before it leaves. */
class Refused extends Error {}

/**
 * The value `json` holds, in a list of one, or nothing where it is no JSON as serde_json reads it.
 *
 * `JSON.parse` takes half a character escaped in a string or a name, a number past the largest
 * there is as infinite, and lists and objects nested to any depth, where serde_json refuses each;
 * so each is refused here too, and so is a value nested in more than {@link JSON_DEPTH} lists and
 * objects. Of a name written twice in an object, the last value is kept, as both keep it.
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
    const text = typeof json === 'string' ? wellFormed(json) : textOf(json);
    if (text === undefined || tooDeep(text)) {
        return undefined;
    }
    try {
        return [
            JSON.parse(text, (name, value: unknown, context: Context = {}) => {
                if (
                    HALF.test(name) ||
                    (typeof value === 'string' && HALF.test(value)) ||
                    value === Infinity ||
                    value === -Infinity
                ) {
                    throw new Refused();
                }
                // Only a number's source is written as an integer is. Where the engine gives no
                // source, the number stays one, which no reader of an integer takes.
                const source = String(context.source);
                return exact && INTEGER.test(source) ? BigInt(source) : value;
            }),
        ];
    } catch {
        return undefined;
    }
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
    const [value] = jsonTree(json, exact) ?? [];
    return jsonMembers(value);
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
 * Whether `text` nests more than {@link JSON_DEPTH} lists and objects, outside of its strings. It
 * is walked a code unit at a time: no character that matters is past ASCII.
 */
function tooDeep(text: string): boolean {
    let depth = 0;
    let within = false;
    let escaped = false;
    for (let at = 0; at < text.length; at++) {
        const unit = text.codePointAt(at);
        if (within) {
            // An escaped character is passed over, so an escaped quote ends nothing.
            within = escaped || unit !== 0x22;
            escaped = !escaped && unit === 0x5c;
        } else if (unit === 0x22) {
            within = true;
        } else if (unit === 0x5b || unit === 0x7b) {
            depth++;
            if (depth > JSON_DEPTH) {
                return true;
            }
        } else if (unit === 0x5d || unit === 0x7d) {
            depth--;
        }
    }
    return false;
}
