import { type Kind } from './error.ts';
/** The members of a JSON object, each read as its type, or a refusal of the object's kind. */
export declare class JsonObject {
    #private;
    private constructor();
    /**
     * The object `json` writes in at most `most` bytes, each integer in it read exact, as
     * serde_json reads one, or a refusal of `kind`.
     */
    static read(json: Uint8Array, most: number, kind: Kind): JsonObject;
    /** The members of the object `value` is, or a refusal of `kind`. */
    static of(value: unknown, kind: Kind): JsonObject;
    /** The names of the members. */
    names(): string[];
    /** The member `name` as it is, `null` included, or nothing where it is not written. */
    value(name: string): unknown;
    /** The member `name` as a text. */
    text(name: string): string;
    /** The member `name` as a truth value. */
    flag(name: string): boolean;
    /** The member `name` as a list. */
    list(name: string): readonly unknown[];
    /** The member `name` as an object. */
    object(name: string): JsonObject;
    /** The member `name` as an integer from `least` to `most`, written as one. */
    integer(name: string, range: readonly [bigint, bigint]): bigint;
    /** The `fewest` to `most` bytes the member `name` writes in base64url. */
    bytes(name: string, fewest?: number, most?: number): Uint8Array<ArrayBuffer>;
    /** Refuses the object, for a check of what was read. */
    refuse(): never;
}
