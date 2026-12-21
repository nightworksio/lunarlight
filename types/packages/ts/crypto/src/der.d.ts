import { type Bytes } from '../../bytes/src/index.ts';
/** The class of a tag: whose numbering its number is in. */
export type TagClass = 'universal' | 'application' | 'context' | 'private';
/**
 * The largest tag number that is read: 2^28 - 1, the most four bytes of a tag's number hold. No
 * structure numbers its fields past a few thousand, and a longer number is refused before it is
 * read.
 */
export declare const MOST_TAG_NUMBER: number;
/**
 * The tag of class `tagClass` and number `number`, constructed of other elements where
 * `constructed` says so. A tag is one number, so that two tags are the same where they are equal:
 * its class and form above 2^28, and its own number below.
 */
export declare function tag(tagClass: TagClass, constructed: boolean, number: number): number;
/** The context tag `[number]` around another element, as an `EXPLICIT` field is written. */
export declare function explicit(number: number): number;
/** The context tag `[number]` in place of a primitive element's own, as an `IMPLICIT` field is written. */
export declare function implicit(number: number): number;
/**
 * The tag a one-byte identifier is, such as `0x30` for a `SEQUENCE` or `0xa0` for `[0]` around
 * another element: its class in the two high bits, whether it is constructed in the next, and its
 * number in the five low ones, as the reader reads it. Nothing where the five low bits are all set,
 * as that byte opens a tag whose number, 31 or more, is written in the bytes after it, or where
 * `byte` is no byte.
 */
export declare function tagFromByte(byte: number): number | undefined;
/** The class of the tag `of`. */
export declare function tagClass(of: number): TagClass;
/** Whether an element of the tag `of` is constructed of other elements. */
export declare function tagConstructed(of: number): boolean;
/** The number of the tag `of` in its class. */
export declare function tagNumber(of: number): number;
export declare const BOOLEAN: number;
export declare const INTEGER: number;
export declare const BIT_STRING: number;
export declare const OCTET_STRING: number;
export declare const NULL: number;
export declare const OID: number;
export declare const ENUMERATED: number;
export declare const UTF8_STRING: number;
export declare const SEQUENCE: number;
export declare const SET: number;
export declare const PRINTABLE_STRING: number;
export declare const IA5_STRING: number;
export declare const UTC_TIME: number;
export declare const GENERALIZED_TIME: number;
/** `[0]` around a structure: the attributes of a PKCS#8 key, and the parameters of an EC private key. */
export declare const CONTEXT_0: number;
/** `[1]` around a structure: the public key of an EC private key, and the one some writers give a PKCS#8 key's. */
export declare const CONTEXT_1: number;
/** `[1]` in place of a `BIT STRING`: the public key of a PKCS#8 key as RFC 5958 writes it. */
export declare const IMPLICIT_1: number;
export declare const RSA_ENCRYPTION: Bytes;
export declare const EC_PUBLIC_KEY: Bytes;
export declare const P256: Bytes;
export declare const P384: Bytes;
export declare const ED25519: Bytes;
/** The contents of the object identifiers `id-ml-dsa-44`, `-65` and `-87` (RFC 9881). */
export declare const ML_DSA_44: Bytes;
export declare const ML_DSA_65: Bytes;
export declare const ML_DSA_87: Bytes;
/** One element that was read: its tag, its content, and the whole of its encoding. */
export interface Element {
    /** The element's tag. */
    readonly tag: number;
    /** The element's content, without its tag and its length. */
    readonly content: Bytes;
    /** The element as it is written, tag and length and content, which a signature over it covers. */
    readonly encoded: Bytes;
}
/** A cursor over DER, which hands out one element at a time. */
export declare class Reader {
    #private;
    constructor(der: Bytes | undefined);
    /** The tag of the next element, without reading it, where it can be read. */
    peek(): number | undefined;
    /**
     * The next element, whatever its tag. A tag number in more bytes than it needs or past
     * `MOST_TAG_NUMBER`, an indefinite length, a length that is not in its shortest form or is
     * longer than the bytes that are left, are each refused, and nothing is taken.
     */
    any(): Element | undefined;
    /** The content of the next element, which must have the tag `tag`. */
    element(tag: number): Bytes | undefined;
    /**
     * The content of the next element where it has the tag `tag`, and nothing where another
     * element or none follows. An element of that tag that cannot be read is left where it is, so
     * the structure it is in does not end where it must, and is refused there.
     */
    optional(tag: number): Bytes | undefined;
    /**
     * The unsigned big-endian value of the next `INTEGER`, without the zero byte that keeps it
     * positive. A negative integer, and one with more leading bytes than it needs, are refused.
     */
    unsigned(): Bytes | undefined;
    /** The small integer the next `INTEGER` holds: the version of a key's structure. */
    version(): number | undefined;
    /** The bytes that have not been read. */
    rest(): Bytes;
    /** Whether every byte has been read: the end of a structure that must not be followed by anything. */
    empty(): boolean;
}
/**
 * The unsigned big-endian value of an `INTEGER`'s content, without the zero byte that keeps it
 * positive. A negative integer, and one with more leading bytes than it needs, are refused.
 */
export declare function unsigned(content: Bytes | undefined): Bytes | undefined;
/** The content of the one element of tag `tag` that is the whole of `der`. */
export declare function whole(der: Bytes | undefined, tag: number): Bytes | undefined;
/** The content of a `BIT STRING` that has no unused bits, which is how a key is written into one. */
export declare function bits(content: Bytes | undefined): Bytes | undefined;
/**
 * The tag and the length that open a DER element of `length` bytes of content, each in its shortest
 * form, the one spelling the reader takes.
 */
export declare function header(tag: number, length: number): Bytes;
/**
 * One DER element of tag `tag` whose content is `parts` one after the other: a structure is written
 * from the elements it holds, each written first.
 */
export declare function write(tag: number, ...parts: readonly Uint8Array[]): Bytes;
/** `bytes` without the zeros in front of them, which say nothing of a number. */
export declare function significant(bytes: Bytes): Bytes;
/**
 * The unsigned big-endian `value` as one DER `INTEGER`: its leading zeros taken off, and one put
 * back where the first bit would make it negative.
 */
export declare function integer(value: Bytes): Bytes;
/** The object identifier whose content is `content`, as DER. */
export declare function oid(content: Bytes): Bytes;
export declare const PRIVATE_KEY = "PRIVATE KEY";
export declare const RSA_PRIVATE_KEY = "RSA PRIVATE KEY";
export declare const EC_PRIVATE_KEY = "EC PRIVATE KEY";
export declare const PUBLIC_KEY = "PUBLIC KEY";
export declare const RSA_PUBLIC_KEY = "RSA PUBLIC KEY";
/** The PEM block of `der` labelled `label`, in lines of 64 characters. */
export declare function armour(der: Bytes, label: string): string;
/**
 * The label and the DER of the one PEM block that is the whole of `text`, with only white space
 * around it. Text before or after the block is refused, and so is a second block: either would let
 * a file hold another key than the one that is read. A block with headers, which is how an
 * encrypted key is written, is refused for its colon. Where `decode` is false, the block is found
 * and its body left as it is, and the DER answered is empty.
 */
export declare function unarmour(text: string, decode?: boolean): [string, Bytes] | undefined;
