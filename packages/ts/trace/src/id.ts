// The ids a trace and a span are known by, drawn from the host's random bytes and written as W3C
// Trace Context writes them.

import { fromHex, hex, type Random } from '@nightworksio/lunarlight-bytes';

/** Hexadecimal digits in lower case, and nothing else. */
const LOWER_HEX = /^[0-9a-f]*$/u;

/**
 * An id: bytes, not all of them zero, written as hexadecimal digits in lower case, two to a byte.
 * An id is no secret, and a person reading a log looks a trace up by it, so it shows its digits.
 */
abstract class Id {
    readonly #bytes: Uint8Array<ArrayBuffer>;

    protected constructor(bytes: Uint8Array) {
        this.#bytes = Uint8Array.from(bytes);
    }

    /** Its bytes, a copy of its own. */
    toBytes(): Uint8Array<ArrayBuffer> {
        return Uint8Array.from(this.#bytes);
    }

    /** Its digits, as a trace context writes them. */
    toString(): string {
        return hex(this.#bytes);
    }

    /** Its digits. */
    toJSON(): string {
        return this.toString();
    }

    /** Whether `other` is the same id. */
    equals(other: Id): boolean {
        return other.toString() === this.toString();
    }
}

/**
 * The id of a trace: sixteen bytes, not all of them zero, written as 32 hexadecimal digits in lower
 * case. Every span of a trace carries it, whichever service made the span, so a collector puts them
 * together by it.
 */
export class TraceId extends Id {
    private constructor(bytes: Uint8Array) {
        super(bytes);
    }

    /** The id of `bytes`; none where they are not sixteen or every one is zero, which is no id. */
    static fromBytes(bytes: Uint8Array): TraceId | undefined {
        return bytes.length === 16 && bytes.some((byte) => byte !== 0)
            ? new TraceId(bytes)
            : undefined;
    }

    /** The id `text` writes: 32 hexadecimal digits in lower case, not all of them zero. */
    static fromHex(text: string): TraceId | undefined {
        const bytes = lowerHex(text, 16);
        return bytes === undefined ? undefined : TraceId.fromBytes(bytes);
    }

    /** An id of sixteen bytes drawn from `random`, which throws where the host gives none. */
    static drawn(random: Random): TraceId {
        return new TraceId(drawn(random, 16));
    }
}

/** The id of a span: eight bytes, not all of them zero, written as 16 hexadecimal digits in lower case. */
export class SpanId extends Id {
    private constructor(bytes: Uint8Array) {
        super(bytes);
    }

    /** The id of `bytes`; none where they are not eight or every one is zero, which is no id. */
    static fromBytes(bytes: Uint8Array): SpanId | undefined {
        return bytes.length === 8 && bytes.some((byte) => byte !== 0)
            ? new SpanId(bytes)
            : undefined;
    }

    /** The id `text` writes: 16 hexadecimal digits in lower case, not all of them zero. */
    static fromHex(text: string): SpanId | undefined {
        const bytes = lowerHex(text, 8);
        return bytes === undefined ? undefined : SpanId.fromBytes(bytes);
    }

    /** An id of eight bytes drawn from `random`, which throws where the host gives none. */
    static drawn(random: Random): SpanId {
        return new SpanId(drawn(random, 8));
    }
}

/** Whether `text` is hexadecimal digits in lower case alone. */
export function isLowerHex(text: string): boolean {
    return LOWER_HEX.test(text);
}

/**
 * The `length` bytes `text` writes in hexadecimal digits in lower case, two to a byte; none where it
 * writes any other number of bytes, or anything else.
 */
function lowerHex(text: string, length: number): Uint8Array<ArrayBuffer> | undefined {
    if (text.length !== length * 2 || !isLowerHex(text)) {
        return undefined;
    }
    return fromHex(text);
}

/**
 * `length` bytes drawn from `random`, of which the last is one where all of them were zero: an id
 * that is none would be read as no id at all, and the chance of drawing it is too small to draw
 * again for.
 */
function drawn(random: Random, length: number): Uint8Array<ArrayBuffer> {
    const bytes = new Uint8Array(length);
    random(bytes);
    if (bytes.every((byte) => byte === 0)) {
        bytes[length - 1] = 1;
    }
    return bytes;
}
