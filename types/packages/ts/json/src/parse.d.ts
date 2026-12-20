import { Limits as BytesLimits } from '../../bytes/src/index.ts';
import { Document, type Json } from './document.ts';
import type { Layout } from './style.ts';
/** The most bytes a text may be by default: a megabyte, as in Rust. */
export declare const BYTES: number;
/** The most arrays and objects open at once by default: 128, as in Rust. */
export declare const DEPTH = 128;
/**
 * The most a text may be read at: how many bytes of its UTF-8, and how many arrays and objects
 * may be open at once. More than a document kept by hand or a service's answer needs, and little
 * enough that a hostile one costs nothing.
 *
 * `new Limits()` gives {@link BYTES} and {@link DEPTH}, and each method that sets a bound answers
 * new limits.
 */
export declare class Limits extends BytesLimits {
    /**
     * At most `bytes` bytes of UTF-8, at most `depth` arrays and objects open at once.
     *
     * @throws {RangeError} where either is not a whole number, or is negative
     */
    constructor(bytes?: number, depth?: number);
}
/**
 * `text` read as one JSON value, its spans counted in the bytes of its UTF-8. A byte order mark at
 * its start is passed over. It throws a {@link JsonError} where the text is longer or deeper than
 * `limits`, or is not JSON. What an edit adds where the text shows no layout of its own is laid out
 * as `layout` says.
 */
export declare function parse(text: string, limits?: Limits, layout?: Layout): Document;
/**
 * `text` read as {@link parse} reads it, and refused as `repeated` where an object in it has a key
 * twice, at the later key of the first such pair, in the order they are written. Of two members
 * with one key, some readers take the first and others the last, so a stranger's text that has
 * one says two things, and whoever reads it next may be told the other. It is the Rust crate's
 * `parse_unique`.
 */
export declare function parseUnique(text: string, limits?: Limits, layout?: Layout): Document;
/**
 * `bytes` read as one JSON object, as {@link parseUnique} reads a text: its bytes as UTF-8, each key
 * once and an object at the root, in one call. What a stranger sends, an answer, a delivery or a
 * record, is read for its members by name, so this is the one step every reader of one takes,
 * within the size and the depth of its own limits: a value that is no object names no member, and
 * a key written twice names two. It is the Rust crate's `parse_object`.
 *
 * It throws a {@link JsonError} of `too_large` for more bytes than `limits` allow, before any is
 * read, as {@link parse} refuses a text; `unexpected` at the first byte that is no part of a UTF-8
 * character, as JSON is written in UTF-8; as {@link parseUnique} for the text; and `not_an_object`
 * at the value, where it is no object.
 */
export declare function parseObject(bytes: Uint8Array, limits?: Limits, layout?: Layout): Document;
/**
 * What `text` says, read as one JSON value: {@link parse}, then {@link Document.value}, which
 * refuses a text with a key written twice as `repeated`.
 */
export declare function read(text: string, limits?: Limits): Json;
