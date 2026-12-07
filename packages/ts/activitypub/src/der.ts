// The DER and the PEM armour keys travel in, read as `lunarlight-crypto` reads them: one-byte
// tags, definite lengths in their shortest form, and unsigned integers. A second spelling of the
// same key is refused, as DER refuses it.

import { type Bytes, fromBase64, joined, same } from '@nightworksio/lunarlight-bytes';

export const INTEGER = 0x02;
export const BIT_STRING = 0x03;
export const OCTET_STRING = 0x04;
export const NULL = 0x05;
export const OID = 0x06;
export const SEQUENCE = 0x30;

export const RSA_ENCRYPTION: Bytes = Uint8Array.from([
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01,
]);
export const EC_PUBLIC_KEY: Bytes = Uint8Array.from([0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]);
export const P256: Bytes = Uint8Array.from([0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]);
export const P384: Bytes = Uint8Array.from([0x2b, 0x81, 0x04, 0x00, 0x22]);
export const ED25519: Bytes = Uint8Array.from([0x2b, 0x65, 0x70]);

/** The most bytes of DER a key is read from, and of text: twice that, for base64 and its lines. */
export const MOST_KEY_BYTES: number = 32 * 1024;

/** A cursor over DER, which hands out one element at a time. */
export class Reader {
    #rest: Bytes;

    constructor(der: Bytes) {
        this.#rest = der;
    }

    /** The tag of the next element, without reading it. */
    peek(): number | undefined {
        return this.#rest[0];
    }

    /** The tag and the content of the next element. */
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
            if (count === 0 || count > 4 || bytes.length < count || bytes[0] === 0) {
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

    /** The unsigned value of the next `INTEGER`, without the zero that keeps it positive. */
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

    /** Whether every byte has been read. */
    empty(): boolean {
        return this.#rest.length === 0;
    }
}

/** The content of the one element of tag `tag` that is the whole of `der`. */
export function whole(der: Bytes, tag: number): Bytes | undefined {
    const reader = new Reader(der);
    const content = reader.element(tag);
    return reader.empty() ? content : undefined;
}

/** The label and the DER of the one PEM block that is the whole of `text`, with only whitespace around it. */
export function unarmour(text: string): [string, Bytes] | undefined {
    const trimmed = text.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');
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
    const quads = inner.replace(/[ \t\n\f\r]/g, '').match(/.{1,4}/gsu) ?? [];
    const parts: Bytes[] = [];
    for (const [index, quad] of quads.entries()) {
        const decoded = fromBase64(quad);
        // A quad that is padded ends the block.
        if (decoded === undefined || (index < quads.length - 1 && quad.endsWith('='))) {
            return undefined;
        }
        parts.push(decoded);
    }
    return [label, joined(parts)];
}

/** The kind of a key, as `lunarlight-crypto` names it. */
export type KeyKind = 'rsa' | 'ed25519' | 'ec_p256' | 'ec_p384';

/** A public key, as it is read from what an actor publishes. */
export interface Public {
    readonly kind: KeyKind;
    /** An RSA key's modulus and exponent, without leading zeros; an Ed25519 key's bytes; an EC key's point. */
    readonly numbers: readonly Bytes[];
}

/** The key a PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block holds, or nothing where it holds none that is read. */
export function publicKey(pem: string): Public | undefined {
    if (pem.length > 2 * MOST_KEY_BYTES) {
        return undefined;
    }
    const [label, der] = unarmour(pem) ?? [];
    if (der === undefined || der.length > MOST_KEY_BYTES) {
        return undefined;
    }
    return label === 'PUBLIC KEY' ? spki(der) : label === 'RSA PUBLIC KEY' ? pkcs1(der) : undefined;
}

function spki(der: Bytes): Public | undefined {
    const info = new Reader(whole(der, SEQUENCE) ?? new Uint8Array());
    const algorithm = new Reader(info.element(SEQUENCE) ?? new Uint8Array());
    const bits = info.element(BIT_STRING);
    const oid = algorithm.element(OID);
    if (bits?.[0] !== 0 || !info.empty() || oid === undefined) {
        return undefined;
    }
    const key = bits.subarray(1);
    if (same(oid, RSA_ENCRYPTION)) {
        const parameters = algorithm.peek() === NULL ? algorithm.element(NULL) : undefined;
        return algorithm.empty() && (parameters?.length ?? 0) === 0 ? pkcs1(key) : undefined;
    }
    if (same(oid, EC_PUBLIC_KEY)) {
        const curve = algorithm.element(OID);
        const kind = curve === undefined ? undefined : curveOf(curve);
        const length = kind === 'ec_p256' ? 32 : 48;
        const holds = algorithm.empty() && key.length === 1 + 2 * length && key[0] === 0x04;
        return kind !== undefined && holds ? { kind, numbers: [key] } : undefined;
    }
    const ed25519 = same(oid, ED25519) && algorithm.empty() && key.length === 32;
    return ed25519 ? { kind: 'ed25519', numbers: [key] } : undefined;
}

/** The curve an object identifier names, where it is one that is read. */
export function curveOf(oid: Bytes): KeyKind | undefined {
    return same(oid, P256) ? 'ec_p256' : same(oid, P384) ? 'ec_p384' : undefined;
}

function pkcs1(der: Bytes): Public | undefined {
    const numbers = new Reader(whole(der, SEQUENCE) ?? new Uint8Array());
    const modulus = significant(numbers.unsigned());
    const exponent = significant(numbers.unsigned());
    const sound =
        numbers.empty() &&
        modulus.length > 0 &&
        modulus.length <= 2048 &&
        exponent.length > 0 &&
        exponent.length <= modulus.length;
    return sound ? { kind: 'rsa', numbers: [modulus, exponent] } : undefined;
}

function significant(number: Bytes | undefined): Bytes {
    const held = number ?? new Uint8Array();
    const start = held.findIndex((byte) => byte !== 0);
    return start < 0 ? new Uint8Array() : held.subarray(start);
}

/** How many bits a key has: an RSA key's modulus from its first bit that is set, or its curve's. */
export function bitsOf(key: Public): number {
    const [first] = key.numbers;
    switch (key.kind) {
        case 'rsa':
            return (first?.length ?? 0) * 8 - Math.clz32(first?.[0] ?? 0) + 24;
        case 'ec_p384':
            return 384;
        default:
            return 256;
    }
}

/** The DER of an element of tag `tag` holding `parts`. */
export function write(tag: number, ...parts: readonly Bytes[]): Bytes {
    const content = joined(parts);
    const length = content.length;
    const head =
        length < 0x80
            ? [length]
            : length < 0x100
              ? [0x81, length]
              : [0x82, length >> 8, length & 0xff];
    return joined([Uint8Array.from([tag, ...head]), content]);
}

/** The unsigned big-endian `value` as one DER `INTEGER`. */
export function integer(value: Bytes): Bytes {
    const trimmed = significant(value);
    return (trimmed[0] ?? 0x80) >= 0x80
        ? write(INTEGER, Uint8Array.of(0), trimmed)
        : write(INTEGER, trimmed);
}

/** The signature the DER `Ecdsa-Sig-Value` `der` holds, as `r` and `s` at `length` bytes each. */
export function fromDer(der: Bytes, length: number): Bytes | undefined {
    const numbers = new Reader(whole(der, SEQUENCE) ?? new Uint8Array());
    const r = numbers.unsigned();
    const s = numbers.unsigned();
    if (r === undefined || s === undefined || !numbers.empty()) {
        return undefined;
    }
    if (r.length > length || s.length > length) {
        return undefined;
    }
    const fixed = new Uint8Array(2 * length);
    fixed.set(r, length - r.length);
    fixed.set(s, 2 * length - s.length);
    return fixed;
}

/** The signature `fixed`, `r` and `s` at the full length of the curve, as the DER of an `Ecdsa-Sig-Value`. */
export function toDer(fixed: Bytes): Bytes {
    const half = fixed.length / 2;
    return write(SEQUENCE, integer(fixed.subarray(0, half)), integer(fixed.subarray(half)));
}
