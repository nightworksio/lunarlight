// The DER that keys and certificates travel in, and the PEM armour around keys (RFC 7468), read
// and written as `lunarlight-crypto` reads and writes them.
//
// A reader asks for each element in the order its structure has them, so nothing here recurses: a
// structure inside another is read by a reader of its own, over its content. Every length is
// checked against the bytes that are left before anything is taken, so no input reads past its
// end, however it is written. DER gives each value one spelling, and only that one is read: a tag
// number in its shortest form, a definite length in its shortest form, and an `INTEGER` with no
// byte it does not need. A tag number may take more than one byte, up to `MOST_TAG_NUMBER`. What
// is not read is left where it was, and the caller says what that means.

import { type Bytes, base64, fromBase64, joined } from '@nightworksio/lunarlight-bytes';

/** The class of a tag: whose numbering its number is in. */
export type TagClass = 'universal' | 'application' | 'context' | 'private';

const CLASSES: readonly TagClass[] = ['universal', 'application', 'context', 'private'];

/**
 * The largest tag number that is read: 2^28 - 1, the most four bytes of a tag's number hold. No
 * structure numbers its fields past a few thousand, and a longer number is refused before it is
 * read.
 */
export const MOST_TAG_NUMBER: number = 2 ** 28 - 1;

/** What a tag's class and form are worth: it is one number, the two above its own number. */
const FORM = 2 ** 28;

/**
 * The tag of class `tagClass` and number `number`, constructed of other elements where
 * `constructed` says so. A tag is one number, so that two tags are the same where they are equal:
 * its class and form above 2^28, and its own number below.
 */
export function tag(tagClass: TagClass, constructed: boolean, number: number): number {
    return (CLASSES.indexOf(tagClass) * 2 + (constructed ? 1 : 0)) * FORM + number;
}

/** The context tag `[number]` around another element, as an `EXPLICIT` field is written. */
export function explicit(number: number): number {
    return tag('context', true, number);
}

/** The context tag `[number]` in place of a primitive element's own, as an `IMPLICIT` field is written. */
export function implicit(number: number): number {
    return tag('context', false, number);
}

/**
 * The tag a one-byte identifier is, such as `0x30` for a `SEQUENCE` or `0xa0` for `[0]` around
 * another element: its class in the two high bits, whether it is constructed in the next, and its
 * number in the five low ones, as the reader reads it. Nothing where the five low bits are all set,
 * as that byte opens a tag whose number, 31 or more, is written in the bytes after it, or where
 * `byte` is no byte.
 */
export function tagFromByte(byte: number): number | undefined {
    if (!Number.isInteger(byte) || byte < 0 || byte > 0xff) {
        return undefined;
    }
    return tagAt(Uint8Array.of(byte))?.[0];
}

/** The class of the tag `of`. */
export function tagClass(of: number): TagClass {
    return CLASSES[Math.floor(of / FORM / 2)] ?? 'private';
}

/** Whether an element of the tag `of` is constructed of other elements. */
export function tagConstructed(of: number): boolean {
    return Math.floor(of / FORM) % 2 === 1;
}

/** The number of the tag `of` in its class. */
export function tagNumber(of: number): number {
    return of % FORM;
}

export const BOOLEAN: number = tag('universal', false, 1);
export const INTEGER: number = tag('universal', false, 2);
export const BIT_STRING: number = tag('universal', false, 3);
export const OCTET_STRING: number = tag('universal', false, 4);
export const NULL: number = tag('universal', false, 5);
export const OID: number = tag('universal', false, 6);
export const ENUMERATED: number = tag('universal', false, 10);
export const UTF8_STRING: number = tag('universal', false, 12);
export const SEQUENCE: number = tag('universal', true, 16);
export const SET: number = tag('universal', true, 17);
export const PRINTABLE_STRING: number = tag('universal', false, 19);
export const IA5_STRING: number = tag('universal', false, 22);
export const UTC_TIME: number = tag('universal', false, 23);
export const GENERALIZED_TIME: number = tag('universal', false, 24);
/** `[0]` around a structure: the attributes of a PKCS#8 key, and the parameters of an EC private key. */
export const CONTEXT_0: number = explicit(0);
/** `[1]` around a structure: the public key of an EC private key, and the one some writers give a PKCS#8 key's. */
export const CONTEXT_1: number = explicit(1);
/** `[1]` in place of a `BIT STRING`: the public key of a PKCS#8 key as RFC 5958 writes it. */
export const IMPLICIT_1: number = implicit(1);

export const RSA_ENCRYPTION: Bytes = Uint8Array.of(
    0x2a,
    0x86,
    0x48,
    0x86,
    0xf7,
    0x0d,
    0x01,
    0x01,
    0x01,
);
export const EC_PUBLIC_KEY: Bytes = Uint8Array.of(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01);
export const P256: Bytes = Uint8Array.of(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07);
export const P384: Bytes = Uint8Array.of(0x2b, 0x81, 0x04, 0x00, 0x22);
export const ED25519: Bytes = Uint8Array.of(0x2b, 0x65, 0x70);
/** The contents of the object identifiers `id-ml-dsa-44`, `-65` and `-87` (RFC 9881). */
export const ML_DSA_44: Bytes = Uint8Array.of(0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11);
export const ML_DSA_65: Bytes = Uint8Array.of(0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x12);
export const ML_DSA_87: Bytes = Uint8Array.of(0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13);

/**
 * The most bytes a long-form length is written in. Four say up to 4 GiB, far beyond any key, and a
 * longer one is refused before it is read.
 */
const LENGTH_BYTES = 4;

const NOTHING: Bytes = new Uint8Array();

/** One element that was read: its tag, its content, and the whole of its encoding. */
export interface Element {
    /** The element's tag. */
    readonly tag: number;
    /** The element's content, without its tag and its length. */
    readonly content: Bytes;
    /** The element as it is written, tag and length and content, which a signature over it covers. */
    readonly encoded: Bytes;
}

/**
 * The tag `der` starts with and the bytes it takes, where it is written in its shortest form: a
 * number below 31 in the first byte, and a larger one in base 128 after it, in at most four bytes
 * and with no leading group of zero.
 */
function tagAt(der: Bytes): [number, number] | undefined {
    const first = der[0];
    if (first === undefined) {
        return undefined;
    }
    const form = (first >> 6) * 2 + ((first >> 5) & 1);
    if ((first & 0x1f) !== 0x1f) {
        return [form * FORM + (first & 0x1f), 1];
    }
    let number = 0;
    for (let at = 1; at <= 4; at += 1) {
        const byte = der[at];
        if (byte === undefined || (at === 1 && byte === 0x80)) {
            return undefined;
        }
        number = number * 128 + (byte & 0x7f);
        if (byte < 0x80) {
            return number >= 0x1f ? [form * FORM + number, at + 1] : undefined;
        }
    }
    return undefined;
}

/** A cursor over DER, which hands out one element at a time. */
export class Reader {
    #rest: Bytes;

    constructor(der: Bytes | undefined) {
        this.#rest = der ?? NOTHING;
    }

    /** The tag of the next element, without reading it, where it can be read. */
    peek(): number | undefined {
        return tagAt(this.#rest)?.[0];
    }

    /**
     * The next element, whatever its tag. A tag number in more bytes than it needs or past
     * `MOST_TAG_NUMBER`, an indefinite length, a length that is not in its shortest form or is
     * longer than the bytes that are left, are each refused, and nothing is taken.
     */
    any(): Element | undefined {
        const found = tagAt(this.#rest);
        const first = found === undefined ? undefined : this.#rest[found[1]];
        if (found === undefined || first === undefined) {
            return undefined;
        }
        let length = first;
        let start = found[1] + 1;
        if (first >= 0x80) {
            const count = first & 0x7f;
            const bytes = this.#rest.subarray(start, start + count);
            if (count === 0 || count > LENGTH_BYTES || bytes.length < count || bytes[0] === 0) {
                return undefined;
            }
            length = bytes.reduce((sum, byte) => sum * 256 + byte, 0);
            if (length < 0x80) {
                return undefined;
            }
            start += count;
        }
        if (this.#rest.length - start < length) {
            return undefined;
        }
        const element = {
            tag: found[0],
            content: this.#rest.subarray(start, start + length),
            encoded: this.#rest.subarray(0, start + length),
        };
        this.#rest = this.#rest.subarray(start + length);
        return element;
    }

    /** The content of the next element, which must have the tag `tag`. */
    element(tag: number): Bytes | undefined {
        const before = this.#rest;
        const found = this.any();
        if (found?.tag !== tag) {
            this.#rest = before;
            return undefined;
        }
        return found.content;
    }

    /**
     * The content of the next element where it has the tag `tag`, and nothing where another
     * element or none follows. An element of that tag that cannot be read is left where it is, so
     * the structure it is in does not end where it must, and is refused there.
     */
    optional(tag: number): Bytes | undefined {
        return this.peek() === tag ? this.element(tag) : undefined;
    }

    /**
     * The unsigned big-endian value of the next `INTEGER`, without the zero byte that keeps it
     * positive. A negative integer, and one with more leading bytes than it needs, are refused.
     */
    unsigned(): Bytes | undefined {
        const before = this.#rest;
        const value = unsigned(this.element(INTEGER));
        if (value === undefined) {
            this.#rest = before;
        }
        return value;
    }

    /** The small integer the next `INTEGER` holds: the version of a key's structure. */
    version(): number | undefined {
        const before = this.#rest;
        const content = this.element(INTEGER);
        const [only] = content ?? [];
        if (content?.length === 1 && only !== undefined && only < 0x80) {
            return only;
        }
        this.#rest = before;
        return undefined;
    }

    /** The bytes that have not been read. */
    rest(): Bytes {
        return this.#rest;
    }

    /** Whether every byte has been read: the end of a structure that must not be followed by anything. */
    empty(): boolean {
        return this.#rest.length === 0;
    }
}

/**
 * The unsigned big-endian value of an `INTEGER`'s content, without the zero byte that keeps it
 * positive. A negative integer, and one with more leading bytes than it needs, are refused.
 */
export function unsigned(content: Bytes | undefined): Bytes | undefined {
    const [first, second] = content ?? [];
    if (content === undefined || first === undefined || first >= 0x80) {
        return undefined;
    }
    if (first !== 0) {
        return content;
    }
    return second !== undefined && second < 0x80 ? undefined : content.subarray(1);
}

/** The content of the one element of tag `tag` that is the whole of `der`. */
export function whole(der: Bytes | undefined, tag: number): Bytes | undefined {
    const reader = new Reader(der);
    const content = reader.element(tag);
    return reader.empty() ? content : undefined;
}

/** The content of a `BIT STRING` that has no unused bits, which is how a key is written into one. */
export function bits(content: Bytes | undefined): Bytes | undefined {
    return content?.[0] === 0 ? content.subarray(1) : undefined;
}

/** The bytes the tag `of` is written as, in its shortest form. */
function identifier(of: number): number[] {
    const number = tagNumber(of);
    const first = (Math.floor(of / FORM) >> 1) * 0x40 + (tagConstructed(of) ? 0x20 : 0);
    if (number < 0x1f) {
        return [first + number];
    }
    const groups: number[] = [];
    for (let left = number; left > 0; left = Math.floor(left / 128)) {
        groups.unshift((left % 128) | (groups.length === 0 ? 0 : 0x80));
    }
    return [first + 0x1f, ...groups];
}

/**
 * The tag and the length that open a DER element of `length` bytes of content, each in its shortest
 * form, the one spelling the reader takes.
 */
export function header(tag: number, length: number): Bytes {
    const head: number[] = [];
    for (let left = length; left > 0; left = Math.floor(left / 256)) {
        head.unshift(left % 256);
    }
    const written = length < 0x80 ? [length] : [0x80 | head.length, ...head];
    return Uint8Array.of(...identifier(tag), ...written);
}

/**
 * One DER element of tag `tag` whose content is `parts` one after the other: a structure is written
 * from the elements it holds, each written first.
 */
export function write(tag: number, ...parts: readonly Uint8Array[]): Bytes {
    const content = joined(parts);
    return joined([header(tag, content.length), content]);
}

/** `bytes` without the zeros in front of them, which say nothing of a number. */
export function significant(bytes: Bytes): Bytes {
    const start = bytes.findIndex((byte) => byte !== 0);
    return start < 0 ? NOTHING : bytes.subarray(start);
}

/**
 * The unsigned big-endian `value` as one DER `INTEGER`: its leading zeros taken off, and one put
 * back where the first bit would make it negative.
 */
export function integer(value: Bytes): Bytes {
    const trimmed = significant(value);
    return (trimmed[0] ?? 0x80) >= 0x80
        ? write(INTEGER, Uint8Array.of(0), trimmed)
        : write(INTEGER, trimmed);
}

/** The object identifier whose content is `content`, as DER. */
export function oid(content: Bytes): Bytes {
    return write(OID, content);
}

export const PRIVATE_KEY = 'PRIVATE KEY';
export const RSA_PRIVATE_KEY = 'RSA PRIVATE KEY';
export const EC_PRIVATE_KEY = 'EC PRIVATE KEY';
export const PUBLIC_KEY = 'PUBLIC KEY';
export const RSA_PUBLIC_KEY = 'RSA PUBLIC KEY';

/** The PEM block of `der` labelled `label`, in lines of 64 characters. */
export function armour(der: Bytes, label: string): string {
    const lines = base64(der).replace(/.{1,64}/g, '$&\n');
    return `-----BEGIN ${label}-----\n${lines}-----END ${label}-----\n`;
}

/**
 * `text` without the white space around it, as Unicode's `White_Space` names it, which is what
 * Rust's `trim` takes away. Each end is read a character at a time, where a pattern anchored at
 * the end would be tried again from every character of a long run.
 */
function withoutSpace(text: string): string {
    let start = 0;
    while (/\p{White_Space}/u.test(text.charAt(start))) {
        start += 1;
    }
    let end = text.length;
    while (/\p{White_Space}/u.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(start, end);
}

/**
 * The label and the DER of the one PEM block that is the whole of `text`, with only white space
 * around it. Text before or after the block is refused, and so is a second block: either would let
 * a file hold another key than the one that is read. A block with headers, which is how an
 * encrypted key is written, is refused for its colon. Where `decode` is false, the block is found
 * and its body left as it is, and the DER answered is empty.
 */
export function unarmour(text: string, decode = true): [string, Bytes] | undefined {
    const trimmed = withoutSpace(text);
    const opened = trimmed.startsWith('-----BEGIN ') ? trimmed.slice('-----BEGIN '.length) : '';
    const at = opened.indexOf('-----');
    const after = opened.slice(at + 5);
    const label = opened.slice(0, at);
    const rest = after.slice(0, -5);
    const end = rest.lastIndexOf('-----END ');
    if (at < 0 || !after.endsWith('-----') || end < 0 || rest.slice(end + 9) !== label) {
        return undefined;
    }
    const inner = rest.slice(0, end);
    if (inner.includes('-----')) {
        return undefined;
    }
    if (!decode) {
        return [label, new Uint8Array()];
    }
    // The Base64 is read whole, as an encoder writes it, so padding ends the block.
    const der = fromBase64(inner.replace(/[ \t\n\f\r]/g, ''));
    return der === undefined ? undefined : [label, der];
}
