/** The most lists and objects one value may be nested in, as serde_json reads JSON. */
export declare const JSON_DEPTH = 127;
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
export declare function jsonTree(json: string | Uint8Array, exact?: boolean): [unknown] | undefined;
/**
 * The object `json` holds, read as {@link jsonTree} reads it, `exact` or not, or nothing where it
 * holds another value or none.
 */
export declare function jsonObject(json: string | Uint8Array, exact?: boolean): Readonly<Record<string, unknown>> | undefined;
/** `value` as the members of a JSON object, where it is one: not `null`, and not a list. */
export declare function jsonMembers(value: unknown): Readonly<Record<string, unknown>> | undefined;
/**
 * Whether `value` is a list: `Array.isArray`, which does not narrow a union that holds a read-only
 * list to the list it holds, as this does.
 */
export declare function isList(value: unknown): value is readonly unknown[];
