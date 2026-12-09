// A structured field's dictionary (RFC 9651), read as the Rust crate `lunarlight-http` reads one:
// the same members, the same refusals, at the same byte.
//
// A text that is not wholly in the grammar is refused whole, as RFC 9651 asks: the field is then
// ignored, never half-read. Reading takes time linear in the text, and a key written again takes
// the place of the value it had, which a `Map` keeps where it first stood.

import { lossy, textOf } from '@nightworksio/lunarlight-bytes';

import { trimmedEnd } from './trim.ts';

/**
 * One bare item: a value without its parameters. A decimal is held in thousandths, so that it is
 * exact; a date is the seconds since 1970 began.
 */
export type Bare =
    | { readonly kind: 'integer'; readonly value: number }
    | { readonly kind: 'decimal'; readonly thousandths: number }
    | { readonly kind: 'string'; readonly value: string }
    | { readonly kind: 'token'; readonly value: string }
    | { readonly kind: 'bytes'; readonly value: Uint8Array }
    | { readonly kind: 'boolean'; readonly value: boolean }
    | { readonly kind: 'date'; readonly value: number }
    | { readonly kind: 'display'; readonly value: string };

/** The parameters of an item or an inner list, by their keys in the order each was first written. */
export type Parameters = ReadonlyMap<string, Bare>;

/** An item: a bare item with its parameters. */
export interface Item {
    readonly bare: Bare;
    readonly parameters: Parameters;
}

/** An inner list: items within parentheses, with the list's own parameters. */
export interface InnerList {
    readonly items: readonly Item[];
    readonly parameters: Parameters;
}

/** A member of a dictionary: an item or an inner list. */
export type Member = Item | InnerList;

/** A dictionary's members, by their keys in the order each was first written. */
export type Dictionary = ReadonlyMap<string, Member>;

/**
 * That a field is not written as RFC 9651 writes one. `at` is the byte of its UTF-8 where reading
 * stopped. It never quotes the field: a field may carry a credential.
 */
export class StructuredError extends Error {
    override readonly name = 'StructuredError';
    /** The reason's name, the same in every language. */
    readonly kind = 'malformed';
    readonly at: number;

    /** @internal */
    constructor(at: number) {
        super(`the field is not written as RFC 9651 writes one, at byte ${at}`);
        this.at = at;
    }
}

/** The most digits of an integer. */
const INTEGER_DIGITS = 15;
/** The most digits of a decimal before its point. */
const WHOLE_DIGITS = 12;
/** The most digits of a decimal after its point. */
const FRACTION_DIGITS = 3;

const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

const isDigit = (byte: number): boolean => byte >= 0x30 && byte <= 0x39;
const isLower = (byte: number): boolean => byte >= 0x61 && byte <= 0x7a;
const isAlpha = (byte: number): boolean => isLower(byte | 0x20);
const keyStart = (byte: number): boolean => isLower(byte) || byte === 0x2a;
const keyByte = (byte: number): boolean =>
    keyStart(byte) || isDigit(byte) || byte === 0x5f || byte === 0x2d || byte === 0x2e;
/** A token character of RFC 9110, a colon or a slash. */
const tokenByte = (byte: number): boolean =>
    isAlpha(byte) || isDigit(byte) || "!#$%&'*+-.^_`|~:/".includes(String.fromCodePoint(byte));
const base64Byte = (byte: number): boolean =>
    isAlpha(byte) || isDigit(byte) || byte === 0x2b || byte === 0x2f || byte === 0x3d;

/**
 * The field `text` as a dictionary (RFC 9651, section 4.2.2). A key written again replaces the
 * value it had where it first stood. A key alone is the boolean `true`, with the parameters
 * written after it. It throws a {@link StructuredError} where the text is no dictionary.
 */
export function dictionary(text: string): Dictionary {
    const reader = new Reader(new TextEncoder().encode(text));
    const members = new Map<string, Member>();
    while (!reader.done()) {
        const key = reader.key();
        const member: Member = reader.eat(0x3d)
            ? reader.member()
            : { bare: { kind: 'boolean', value: true }, parameters: reader.parameters() };
        members.set(key, member);
        if (reader.listEnds()) {
            break;
        }
    }
    return members;
}

/** What is left of a field being read. */
class Reader {
    readonly #bytes: Uint8Array;
    #at: number;
    readonly #end: number;

    /** A field's bytes without the spaces around it, which RFC 9651 reads past; tabs are not passed over. */
    constructor(bytes: Uint8Array) {
        let start = 0;
        let end = bytes.length;
        while (bytes[start] === 0x20) {
            start++;
        }
        while (end > start && bytes[end - 1] === 0x20) {
            end--;
        }
        this.#bytes = bytes;
        this.#at = start;
        this.#end = end;
    }

    #malformed(): StructuredError {
        return new StructuredError(this.#at);
    }

    done(): boolean {
        return this.#at >= this.#end;
    }

    #peek(): number | undefined {
        return this.done() ? undefined : this.#bytes[this.#at];
    }

    eat(byte: number): boolean {
        const found = this.#peek() === byte;
        if (found) {
            this.#at++;
        }
        return found;
    }

    /** The next byte, taken. */
    #take(): number {
        const byte = this.#peek();
        if (byte === undefined) {
            throw this.#malformed();
        }
        this.#at++;
        return byte;
    }

    #takeWhile(keep: (byte: number) => boolean): Uint8Array {
        const start = this.#at;
        for (let byte = this.#peek(); byte !== undefined && keep(byte); byte = this.#peek()) {
            this.#at++;
        }
        return this.#bytes.subarray(start, this.#at);
    }

    /**
     * Past the comma between two members, with the space around it. Whether the text ended
     * instead; a comma with nothing after it is refused.
     */
    listEnds(): boolean {
        const space = (byte: number) => byte === 0x20 || byte === 0x09;
        this.#takeWhile(space);
        if (this.done()) {
            return true;
        }
        if (!this.eat(0x2c)) {
            throw this.#malformed();
        }
        this.#takeWhile(space);
        if (this.done()) {
            throw this.#malformed();
        }
        return false;
    }

    /** An item or an inner list. */
    member(): Member {
        return this.eat(0x28) ? this.#innerList() : this.#item();
    }

    /** An inner list, after its `(`. */
    #innerList(): InnerList {
        const items: Item[] = [];
        for (;;) {
            this.#takeWhile((byte) => byte === 0x20);
            if (this.eat(0x29)) {
                return { items, parameters: this.parameters() };
            }
            items.push(this.#item());
            const next = this.#peek();
            if (next !== 0x20 && next !== 0x29) {
                throw this.#malformed();
            }
        }
    }

    #item(): Item {
        return { bare: this.#bare(), parameters: this.parameters() };
    }

    /** Parameters, each after a `;`. A key written again replaces the value it had where it first stood. */
    parameters(): Parameters {
        const parameters = new Map<string, Bare>();
        while (this.eat(0x3b)) {
            this.#takeWhile((byte) => byte === 0x20);
            const key = this.key();
            parameters.set(key, this.eat(0x3d) ? this.#bare() : { kind: 'boolean', value: true });
        }
        return parameters;
    }

    key(): string {
        const first = this.#peek();
        if (first === undefined || !keyStart(first)) {
            throw this.#malformed();
        }
        // A key, a token and a byte sequence take ASCII alone, which is read as it is.
        return lossy(this.#takeWhile(keyByte));
    }

    #bare(): Bare {
        const byte = this.#peek();
        if (byte === 0x2d || (byte !== undefined && isDigit(byte))) {
            return this.#number();
        }
        if (byte === 0x22) {
            return { kind: 'string', value: this.#string() };
        }
        if (byte === 0x2a || (byte !== undefined && isAlpha(byte))) {
            this.#at++;
            const rest = lossy(this.#takeWhile(tokenByte));
            return { kind: 'token', value: String.fromCodePoint(byte) + rest };
        }
        switch (byte) {
            case 0x3a:
                return this.#byteSequence();
            case 0x3f:
                return this.#boolean();
            case 0x40:
                return this.#date();
            case 0x25:
                return this.#display();
            default:
                throw this.#malformed();
        }
    }

    /** An integer or a decimal. */
    #number(): Bare {
        const negative = this.eat(0x2d);
        const first = this.#peek();
        if (first === undefined || !isDigit(first)) {
            throw this.#malformed();
        }
        const whole = this.#takeWhile(isDigit);
        const sign = negative ? -1 : 1;
        if (!this.eat(0x2e)) {
            if (whole.length > INTEGER_DIGITS) {
                throw this.#malformed();
            }
            // `+ 0` makes `-0` the zero it is.
            return { kind: 'integer', value: sign * digits(whole) + 0 };
        }
        if (whole.length > WHOLE_DIGITS) {
            throw this.#malformed();
        }
        const fraction = this.#takeWhile(isDigit);
        if (fraction.length === 0 || fraction.length > FRACTION_DIGITS) {
            throw this.#malformed();
        }
        const thousandths =
            digits(whole) * 1000 + digits(fraction) * 10 ** (FRACTION_DIGITS - fraction.length);
        return { kind: 'decimal', thousandths: sign * thousandths + 0 };
    }

    /** A string, from its opening quote. */
    #string(): string {
        this.#at++;
        let text = '';
        for (;;) {
            const byte = this.#take();
            if (byte === 0x22) {
                return text;
            }
            if (byte === 0x5c) {
                const escaped = this.#take();
                if (escaped !== 0x22 && escaped !== 0x5c) {
                    throw this.#malformed();
                }
                text += String.fromCodePoint(escaped);
            } else if (byte >= 0x20 && byte <= 0x7e) {
                text += String.fromCodePoint(byte);
            } else {
                throw this.#malformed();
            }
        }
    }

    /** A byte sequence, from its opening colon. */
    #byteSequence(): Bare {
        this.#at++;
        const written = this.#takeWhile(base64Byte);
        if (!this.eat(0x3a)) {
            throw this.#malformed();
        }
        const value = lenient(lossy(written));
        if (value === undefined) {
            throw this.#malformed();
        }
        return { kind: 'bytes', value };
    }

    #boolean(): Bare {
        this.#at++;
        const byte = this.#take();
        if (byte !== 0x30 && byte !== 0x31) {
            throw this.#malformed();
        }
        return { kind: 'boolean', value: byte === 0x31 };
    }

    /** A date, from its `@`: an integer, and never a decimal. */
    #date(): Bare {
        this.#at++;
        const number = this.#number();
        if (number.kind !== 'integer') {
            throw this.#malformed();
        }
        return { kind: 'date', value: number.value };
    }

    /**
     * A display string, from its `%`: printable ASCII, and each other byte of its UTF-8 as `%` and
     * two lower-case hex digits. RFC 9651 refuses upper case, so a display string has one spelling.
     */
    #display(): Bare {
        this.#at++;
        if (!this.eat(0x22)) {
            throw this.#malformed();
        }
        const bytes: number[] = [];
        for (;;) {
            const byte = this.#take();
            if (byte === 0x22) {
                const value = textOf(Uint8Array.from(bytes));
                if (value === undefined) {
                    throw this.#malformed();
                }
                return { kind: 'display', value };
            }
            if (byte === 0x25) {
                const high = lowerHex(this.#peek());
                this.#at = Math.min(this.#at + 1, this.#end);
                const low = lowerHex(this.#peek());
                this.#at = Math.min(this.#at + 1, this.#end);
                if (high === undefined || low === undefined) {
                    throw this.#malformed();
                }
                bytes.push((high << 4) | low);
            } else if (byte >= 0x20 && byte <= 0x7e) {
                bytes.push(byte);
            } else {
                throw this.#malformed();
            }
        }
    }
}

/** The number the decimal digits `bytes` write. */
function digits(bytes: Uint8Array): number {
    let sum = 0;
    for (const byte of bytes) {
        sum = sum * 10 + (byte - 0x30);
    }
    return sum;
}

/** The value of a lower-case hex digit. */
function lowerHex(byte: number | undefined): number | undefined {
    if (byte === undefined) {
        return undefined;
    }
    if (isDigit(byte)) {
        return byte - 0x30;
    }
    return byte >= 0x61 && byte <= 0x66 ? byte - 0x57 : undefined;
}

/**
 * The bytes the base64 `written` holds, as RFC 9651 asks a reader to take them: padded or not,
 * and with bits after the last byte that are not zero, since writers differ on both and the bytes
 * are the same. Padding stands only at the end of the last group, after two symbols at least.
 */
function lenient(written: string): Uint8Array | undefined {
    const remainder = written.length % 4;
    const cut = remainder === 0 ? Math.max(written.length - 4, 0) : written.length - remainder;
    const last = trimmedEnd(written.slice(cut), /=/);
    const sound =
        !written.slice(0, cut).includes('=') &&
        !last.includes('=') &&
        (written === '' || last.length >= 2);
    if (!sound) {
        return undefined;
    }
    const out: number[] = [];
    let bits = 0;
    let held = 0;
    for (const symbol of written.slice(0, cut) + last) {
        bits = ((bits << 6) | ALPHABET.indexOf(symbol)) & 0xffff;
        held += 6;
        if (held >= 8) {
            held -= 8;
            out.push((bits >> held) & 0xff);
        }
    }
    return Uint8Array.from(out);
}
