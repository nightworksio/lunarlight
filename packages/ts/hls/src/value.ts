// An attribute's value, and the types RFC 8216 §4.2 reads it as.
//
// The type of a value is the attribute's, not the value's: `6` is a decimal integer to one
// attribute, a decimal floating-point number to another, and an enumerated string to a third. So
// a value is kept as it is written, and read as a type only when the caller, who knows the
// attribute, asks for that type.

import { MOST_U64, byteLength, cut } from '@nightworksio/lunarlight-shared';
import { fromHex } from '@nightworksio/lunarlight-encoding';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

/** The most digits a decimal integer has (RFC 8216 §4.2): 2⁶⁴ − 1 has 20. */
export const MOST_DIGITS = 20;

/**
 * One attribute's value: its text once its variables are replaced, and whether it was quoted.
 *
 * A value may be an address with a token in it, so its text is held in a private field, which
 * nothing that walks an object's properties reaches, and Node's inspector and its JSON say whether
 * it is quoted and how long it is, and never what it says.
 */
export class Value {
    readonly #text: string;
    /** Whether the value was a quoted string. */
    readonly isQuoted: boolean;

    /** @internal */
    constructor(text: string, quoted: boolean) {
        this.#text = text;
        this.isQuoted = quoted;
    }

    /** The value's text, without its quotes where it was quoted. */
    get text(): string {
        return this.#text;
    }

    /**
     * The value `written` as an attribute list holds it: a quoted string with its quotes, or an
     * unquoted string with no quote, comma, space or tab in it. Nothing where it is neither, or
     * empty.
     *
     * Nothing is replaced: a reference to a variable stays as it is written.
     */
    static of(written: string): Value | undefined {
        if (written.length > 1 && written.startsWith('"') && written.endsWith('"')) {
            const inside = written.slice(1, -1);
            return quotable(inside) ? new Value(inside, true) : undefined;
        }
        return /^[^",\t\r\n ]+$/u.test(written) ? new Value(written, false) : undefined;
    }

    /** The value as written in an attribute list: its text, quoted where it was. */
    written(): string {
        return this.isQuoted ? `"${this.text}"` : this.text;
    }

    /** The text of a quoted string. */
    asQuoted(): string | undefined {
        return this.isQuoted ? this.text : undefined;
    }

    /** The items of an enumerated-string-list: a quoted string of items parted by commas. */
    asList(): string[] | undefined {
        return this.asQuoted()?.split(',');
    }

    /** An unquoted string, which an enumerated string is. */
    asEnumerated(): string | undefined {
        return this.isQuoted ? undefined : this.text;
    }

    /** A decimal integer: 1 to 20 digits, at most 2⁶⁴ − 1. */
    asInteger(): bigint | undefined {
        return integer(this.asEnumerated());
    }

    /**
     * The digits of a hexadecimal sequence, after its `0x` or `0X`.
     *
     * RFC 8216 writes the digits in capitals. Small letters are read too: they say the same bytes,
     * and initialisation vectors are written in them often enough that a reader refusing them
     * refuses real streams.
     */
    asHex(): string | undefined {
        return this.isQuoted
            ? undefined
            : /^0[xX](?<digits>[0-9A-Fa-f]+)$/u.exec(this.text)?.groups?.['digits'];
    }

    /**
     * The bytes of a hexadecimal sequence. An odd number of digits is read as if a `0` stood before
     * them, as the number it writes.
     */
    asHexBytes(): Uint8Array | undefined {
        const digits = this.asHex();
        return digits === undefined
            ? undefined
            : fromHex(digits.padStart(digits.length + (digits.length % 2), '0'));
    }

    /**
     * A decimal floating-point number: digits with at most one `.` among them, and at least one
     * digit.
     */
    asFloat(): number | undefined {
        return float(this.asEnumerated());
    }

    /**
     * A signed decimal floating-point number: a decimal floating-point number, with a `-` before it
     * where it is negative.
     */
    asSignedFloat(): number | undefined {
        const text = this.asEnumerated();
        const magnitude = text?.startsWith('-') === true ? float(text.slice(1)) : undefined;
        return magnitude === undefined ? float(text) : -magnitude;
    }

    /** A decimal resolution: two decimal integers parted by a small `x`, the width and the height. */
    asResolution(): [width: bigint, height: bigint] | undefined {
        const [width, height] =
            (this.isQuoted ? undefined : cut(this.text, 'x'))?.map(integer) ?? [];
        return width === undefined || height === undefined ? undefined : [width, height];
    }

    /** Whether it is quoted, and how long it is, in bytes of UTF-8 as in Rust. */
    toJSON(): { readonly quoted: boolean; readonly length: number } {
        return { quoted: this.isQuoted, length: byteLength(this.text) };
    }
}

inspectedAs(Value, 'Value', (value) => value.toJSON());

/** Whether a quoted string can hold `text`: no line end and no double quote (RFC 8216 §4.2). */
export function quotable(text: string): boolean {
    return !/["\r\n]/u.test(text);
}

/** `text` as a decimal integer of RFC 8216 §4.2. */
export function integer(text: string | undefined): bigint | undefined {
    if (text === undefined || text.length > MOST_DIGITS || !/^\d+$/u.test(text)) {
        return undefined;
    }
    const read = BigInt(text);
    return read > MOST_U64 ? undefined : read;
}

/** `text` as a decimal floating-point number of RFC 8216 §4.2. */
export function float(text: string | undefined): number | undefined {
    return text !== undefined && /^(?:\d+(?:\.\d*)?|\.\d+)$/u.test(text) ? Number(text) : undefined;
}
