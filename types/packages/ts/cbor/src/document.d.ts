import { Limits } from './limits.ts';
/** What an item is. */
export type Shape = 'integer' | 'bytes' | 'text' | 'array' | 'map' | 'bool' | 'null';
/**
 * A CBOR integer: from −2⁶⁴ to 2⁶⁴ − 1, as major types 0 and 1 write them, which no number holds
 * whole. It is held as major type 1 holds it, a sign and a magnitude.
 */
export declare class Integer {
    #private;
    /** @internal */
    constructor(negative: boolean, magnitude: bigint);
    /** Whether it is below zero. */
    isNegative(): boolean;
    /** The integer, which a bigint always holds. */
    toBigInt(): bigint;
    /** The integer, where a number holds it exactly, as every label and algorithm of COSE is held. */
    toNumber(): number | undefined;
    /** The integer in decimal, with a `-` before one below zero. */
    toString(): string;
}
/** One item as the walk reads it. */
interface Node {
    readonly shape: Shape;
    /** The integer, the bytes or the text it is, or the boolean. */
    readonly value: Integer | Uint8Array<ArrayBuffer> | string | boolean | null;
    /** How many items it holds, a key and its value two. */
    readonly count: number;
    /** The first byte of its head. */
    readonly start: number;
    /** The byte after its last. */
    end: number;
    /** The index of the node after it and all it holds. */
    next: number;
}
/** One item of a `Document`: the outermost, or one a map or an array holds. */
export declare class Item {
    #private;
    /** @internal */
    constructor(bytes: Uint8Array<ArrayBuffer>, nodes: readonly Node[], index: number);
    /** What it is. */
    shape(): Shape;
    /** The bytes it is written in, head and all it holds, as they were handed over. */
    raw(): Uint8Array<ArrayBuffer>;
    /** The integer it is, where it is one. */
    integer(): Integer | undefined;
    /** The bytes of the byte string it is, where it is one. */
    bytes(): Uint8Array<ArrayBuffer> | undefined;
    /** The text it is, where it is a text string. */
    text(): string | undefined;
    /** The items of the array it is, in order, where it is one. */
    array(): Item[] | undefined;
    /** The entries of the map it is, where it is one. */
    map(): Entries | undefined;
    /** The boolean it is, where it is `false` or `true`. */
    boolean(): boolean | undefined;
    /** Whether it is `null`. */
    isNull(): boolean;
}
/**
 * The entries of a map, each key with its value, the keys in the order they are written in, which
 * is the order of their bytes. No key is written twice, so a key looked up has one value at most.
 */
export declare class Entries {
    #private;
    /** @internal */
    constructor(pairs: readonly (readonly [Item, Item])[]);
    /** Each key with its value, in order. */
    pairs(): readonly (readonly [Item, Item])[];
    /** How many keys the map has. */
    get size(): number;
    /** The value of the key that is the integer `key`, where the map has one. */
    integer(key: number | bigint): Item | undefined;
    /** The value of the key that is the text `key`, where the map has one. */
    text(key: string): Item | undefined;
}
/** One CBOR item, read in CTAP2's canonical form within `Limits`. */
export declare class Document {
    #private;
    private constructor();
    /**
     * The one item `bytes` hold, with nothing after it.
     *
     * @throws {CborError} why the bytes are not one item in canonical form within `limits`
     */
    static read(bytes: Uint8Array, limits?: Limits): Document;
    /**
     * The item `bytes` begin with, whatever follows it, which `length()` says where it begins.
     * `limits` bounds all of `bytes`, what follows the item among them.
     *
     * @throws {CborError} why the bytes do not begin with an item in canonical form within `limits`
     */
    static readPrefix(given: Uint8Array, limits?: Limits): Document;
    /** The outermost item. */
    root(): Item;
    /** How many bytes the item is written in, from the first. */
    length(): number;
}
export {};
