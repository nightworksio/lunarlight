// The DER that keys travel in, and the PEM armour around it (RFC 7468), read and written as
// `lunarlight-crypto` reads and writes them.
//
// Only what the key structures need is read: one-byte tags, definite lengths in their shortest
// form, and unsigned integers. A key reader asks for each element in the order its structure has
// them, so nothing here recurses, and a length is checked against the bytes that are left before
// anything is taken: no input reads past its end, however it is written.

import { type Bytes, base64, fromBase64, joined } from '@nightworksio/lunarlight-bytes';

export const INTEGER = 0x02;
export const BIT_STRING = 0x03;
export const OCTET_STRING = 0x04;
export const NULL = 0x05;
export const OID = 0x06;
export const SEQUENCE = 0x30;
/** `[0]` around a structure: the attributes of a PKCS#8 key, and the parameters of an EC private key. */
export const CONTEXT_0 = 0xa0;
/** `[1]` around a structure: the public key of an EC private key, and the one some writers give a PKCS#8 key's. */
export const CONTEXT_1 = 0xa1;
/** `[1]` in place of a `BIT STRING`: the public key of a PKCS#8 key as RFC 5958 writes it. */
export const IMPLICIT_1 = 0x81;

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

/**
 * The most bytes a long-form length is written in. Four say up to 4 GiB, far beyond any key, and a
 * longer one is refused before it is read.
 */
const LENGTH_BYTES = 4;

const NOTHING: Bytes = new Uint8Array();

/** A cursor over DER, which hands out one element at a time. */
export class Reader {
    #rest: Bytes;

    constructor(der: Bytes | undefined) {
        this.#rest = der ?? NOTHING;
    }

    /** The tag of the next element, without reading it. */
    peek(): number | undefined {
        return this.#rest[0];
    }

    /**
     * The tag and the content of the next element. A tag whose number takes more than one byte, an
     * indefinite length, and a length that is not in its shortest form are refused, as DER refuses
     * them: each is a second spelling of the same key.
     */
    any(): [number, Bytes] | undefined {
        const [tag, first] = this.#rest;
        if (tag === undefined || first === undefined || (tag & 0x1f) === 0x1f) {
            return undefined;
        }
        let length = first;
        let start = 2;
        if (first >= 0x80) {
            const count = first & 0x7f;
            const bytes = this.#rest.subarray(2, 2 + count);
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
        const content = this.#rest.subarray(start, start + length);
        this.#rest = this.#rest.subarray(start + length);
        return [tag, content];
    }

    /** The content of the next element, which must have the tag `tag`. */
    element(tag: number): Bytes | undefined {
        const before = this.#rest;
        const found = this.any();
        if (found?.[0] !== tag) {
            this.#rest = before;
            return undefined;
        }
        return found[1];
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
        const content = this.element(INTEGER);
        const [first, second] = content ?? [];
        if (content === undefined || first === undefined || first >= 0x80) {
            return undefined;
        }
        if (first !== 0) {
            return content;
        }
        return second !== undefined && second < 0x80 ? undefined : content.subarray(1);
    }

    /** The small integer the next `INTEGER` holds: the version of a key's structure. */
    version(): number | undefined {
        const content = this.element(INTEGER);
        const [only] = content ?? [];
        return content?.length === 1 && only !== undefined && only < 0x80 ? only : undefined;
    }

    /** Whether every byte has been read: the end of a structure that must not be followed by anything. */
    empty(): boolean {
        return this.#rest.length === 0;
    }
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

/** One DER element of tag `tag` whose content is `parts` one after the other. */
export function write(tag: number, ...parts: readonly Uint8Array[]): Bytes {
    const content = joined(parts);
    const head: number[] = [];
    for (let left = content.length; left > 0; left = Math.floor(left / 256)) {
        head.unshift(left % 256);
    }
    const length = content.length < 0x80 ? [content.length] : [0x80 | head.length, ...head];
    return joined([Uint8Array.of(tag, ...length), content]);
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
 * encrypted key is written, is refused for its colon.
 */
export function unarmour(text: string): [string, Bytes] | undefined {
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
    const written = inner.replace(/[ \t\n\f\r]/g, '');
    const quads = written.match(/.{1,4}/gsu) ?? [];
    const parts: Bytes[] = [];
    for (const [index, quad] of quads.entries()) {
        const decoded = fromBase64(quad);
        // A quad that is padded ends the block.
        if (decoded === undefined || (index < quads.length - 1 && decoded.length < 3)) {
            return undefined;
        }
        parts.push(decoded);
    }
    return [label, joined(parts)];
}
