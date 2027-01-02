// Text from bytes: UTF-8, UTF-16 in either byte order, or Windows-1252.

import { type Bytes, textOf, utf8, validUpTo, wholeWithin } from '@nightworksio/lunarlight-shared';

import { Place } from './place.ts';
import { weight } from './position.ts';
import { type Ends, lineIn } from './split.ts';

/** The byte order mark of UTF-8, which some tools open a file with. */
const UTF8_MARK = [0xef, 0xbb, 0xbf];

/**
 * What the bytes `0x80` to `0x9F` are in Windows-1252, where ISO-8859-1 has control characters.
 * WHATWG's encoding standard leaves no byte undefined: the five that Microsoft's own table leaves
 * out, `0x81`, `0x8D`, `0x8F`, `0x90` and `0x9D`, are the control characters of the same number, as
 * every browser reads them.
 */
const WINDOWS_1252 = '€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008DŽ\u008F' + '\u0090‘’“”•–—˜™š›œ\u009DžŸ';

/**
 * The character `byte` is in Windows-1252, as WHATWG's encoding standard reads it.
 *
 * Every byte is a character: below `0x80` it is ASCII, from `0xA0` the character of the same number,
 * as in ISO-8859-1, and between them the table of Windows-1252, whose five gaps are the control
 * characters of their number. It is also what HTML's `&#150;` means, which is why a reader of HTML
 * asks it too.
 *
 * @throws {DecodeError} `not_a_byte` where `byte` is no whole number from 0 to 255, which the Rust
 *   crate's `u8` cannot be
 */
export function windows1252(byte: number): string {
    if (!wholeWithin(byte, 0, 0xff)) {
        throw DecodeError.notAByte(byte);
    }
    return WINDOWS_1252[byte - 0x80] ?? String.fromCodePoint(byte);
}

/**
 * The encoding a text was read in, by its name in WHATWG's encoding standard, in lower case: what a
 * header or a declaration names it by.
 */
export type Encoding = 'utf-8' | 'utf-16le' | 'utf-16be' | 'windows-1252';

/**
 * How many bytes of `encoding` the character of UTF-8 that begins with `byte` was read from. A
 * character counts at its first byte, so a byte that continues one counts none.
 */
function sourceWeight(encoding: Encoding, byte: number): number {
    switch (encoding) {
        case 'utf-8':
            return 1;
        case 'windows-1252':
            return weight('char', byte);
        default:
            return weight('utf16', byte) * 2;
    }
}

/**
 * Each way bytes are not read as text, by the name it has in every language, and `not_a_byte`, a
 * number handed over as a byte that is none, which a `number` can be and the Rust crate's `u8` not.
 */
export type DecodeKind = 'too_large' | 'not_utf8' | 'lone_surrogate' | 'odd_length' | 'not_a_byte';

/**
 * Why bytes are not read as text: its kind, and where, but for bytes too many to read at all and
 * for a number that is no byte. It holds numbers and nothing of the bytes, so it may be printed:
 * `line 2: byte 3 is not UTF-8`.
 */
export class DecodeError extends Error {
    override readonly name = 'DecodeError';
    /** The kind, the same in every language. */
    readonly kind: DecodeKind;
    /** Where the first fault is: the byte of the bytes, a mark counted, and its line. */
    readonly place: Place | undefined;

    private constructor(kind: DecodeKind, place: Place | undefined, says: string) {
        super(place === undefined ? says : `${place.toString()}: ${says}`);
        this.kind = kind;
        this.place = place;
    }

    /** There are more than `most` bytes, which is more than is read. */
    static tooLarge(most: number): DecodeError {
        return new DecodeError(
            'too_large',
            undefined,
            most === 1
                ? 'there is more than 1 byte, which is more than is read'
                : `there are more than ${most} bytes, which is more than is read`,
        );
    }

    /** `value` was handed over as a byte, and is no whole number from 0 to 255. */
    static notAByte(value: number): DecodeError {
        const says = `${value} is no byte, a whole number from 0 to 255`;
        return new DecodeError('not_a_byte', undefined, says);
    }

    /** The fault of `kind` at `place`. */
    static at(kind: Exclude<DecodeKind, 'too_large' | 'not_a_byte'>, place: Place): DecodeError {
        const at = place.offset;
        const says = {
            not_utf8: `byte ${at} is not UTF-8`,
            lone_surrogate: `the UTF-16 code unit at byte ${at} is half of a surrogate pair without its other half`,
            odd_length: `byte ${at} is the last, and half of a UTF-16 code unit`,
        }[kind];
        return new DecodeError(kind, place, says);
    }

    /** The byte the fault is at, a mark counted: nothing for a refusal that has no place. */
    get at(): number | undefined {
        return this.place?.offset;
    }

    /** The line the text read before the fault ends on: nothing for a refusal that has no place. */
    get line(): number | undefined {
        return this.place?.line;
    }
}

/**
 * Text read from bytes, with the encoding it was read in and the way back to the bytes.
 *
 * A reader of the text finds a fault, or holds a line to a bound, in the text's UTF-8;
 * {@link Decoded.sourceOffset} and {@link Decoded.sourceLength} say where that is in the bytes, and
 * how many it took. It shows how long the text is and what it was read in, and never what it says.
 */
export class Decoded {
    readonly #text: string;
    readonly #written: Bytes;
    readonly #encoding: Encoding;
    /** How many bytes the byte order mark took, which are not in the text. */
    readonly #mark: number;

    constructor(text: string, encoding: Encoding, mark: number) {
        this.#text = text;
        this.#written = utf8(text);
        this.#encoding = encoding;
        this.#mark = mark;
    }

    /** The text. */
    text(): string {
        return this.#text;
    }

    /** The encoding the bytes were read in. */
    encoding(): Encoding {
        return this.#encoding;
    }

    /**
     * Whether the bytes opened with a byte order mark, which the text leaves out. A writer that puts
     * the text back writes one again.
     */
    marked(): boolean {
        return this.#mark > 0;
    }

    /** Its length and encoding, never the text. */
    toString(): string {
        const marked = this.marked();
        return `Decoded { bytes: ${this.#written.length}, encoding: ${this.#encoding}, marked: ${marked} }`;
    }

    /**
     * How many of the bytes the part of the text's UTF-8 from `start` up to `end` was read from.
     *
     * A character counts where it begins, so a part that starts or ends inside one counts it whole
     * or not at all, and a part past the end of the text counts up to the end. A reader that holds
     * each line to a bound of bytes counts the bytes that were sent, and not what they decode into.
     */
    sourceLength(start: number, end: number): number {
        let length = 0;
        for (const byte of this.#written.subarray(start, end)) {
            length += sourceWeight(this.#encoding, byte);
        }
        return length;
    }

    /**
     * The byte of the bytes that the byte `offset` of the text's UTF-8 was read from, its byte order
     * mark counted: where a reader of the text says a fault is in the file that was sent. An offset
     * inside a character is where the bytes of the character end, and one past the end of the text
     * the end of the bytes.
     */
    sourceOffset(offset: number): number {
        return this.#mark + this.sourceLength(0, offset);
    }
}

/**
 * How bytes are read as text: how many are read at most, and which encodings they may be in.
 *
 * A file from another tool says what it is written in only by how it starts, if at all. So a reading
 * looks, in this order:
 *
 * 1. At how many bytes there are. More than the bound are refused before one of them is decoded, so
 *    the bound holds whatever the text would decode into.
 * 2. At a byte order mark of UTF-16, `FF FE` or `FE FF`, where {@link Decoding.utf16} asks for it.
 *    The mark decides: what follows it is UTF-16 in that byte order, or is refused.
 * 3. At the first character a format starts with, where {@link Decoding.startingWith} names one: XML
 *    starts with `<`, so `3C 00` is UTF-16 with the low byte first and `00 3C` with the high byte
 *    first, though neither has a mark.
 * 4. At whether the bytes are UTF-8. If they are, they are read as that, a byte order mark of UTF-8
 *    they open with left out of the text.
 * 5. At whether the caller reads old exports: with {@link Decoding.windows1252}, bytes that are not
 *    UTF-8 are read as Windows-1252, every one of them, a mark of UTF-8 they open with included. A
 *    file has one encoding: one stray byte reads the whole file as Windows-1252, never a part of it.
 *
 * Bytes that are none of these are refused. Nothing is ever replaced: a byte that is not UTF-8, or
 * half of a UTF-16 surrogate pair without its other half, is a {@link DecodeError} that says where it
 * is, never the replacement character, so text read here and written back is the text that was
 * sent. It never changes: each method that sets something answers a new reading.
 */
export class Decoding {
    readonly #most: number;
    #ends: Ends = 'all';
    #utf16 = false;
    #first: number | undefined = undefined;
    #windows1252 = false;

    /**
     * At most `most` bytes, counted before they are decoded, read as UTF-8. There is no default: how
     * long a text may be is the reader's to say, and the same bound means a different length of text
     * in each encoding.
     */
    constructor(most: number) {
        this.#most = most;
    }

    /**
     * Bytes that open with a byte order mark of UTF-16 are UTF-16 in its byte order. Off unless set:
     * a reader of a format that is never UTF-16 reads `FF FE` as what it is not.
     */
    utf16(): Decoding {
        const made = this.#copy();
        made.#utf16 = true;
        return made;
    }

    /**
     * The format's text starts with `first`, so bytes that open with it and a zero are UTF-16 even
     * without a mark: `first` and then `00` with the low byte first, `00` and then `first` with the
     * high byte first. It reads UTF-16 by its mark too, as {@link Decoding.utf16} does.
     *
     * Only one character of ASCII that is not NUL tells anything, since only it is one byte and a
     * zero in UTF-16; any other is not looked for.
     */
    startingWith(first: string): Decoding {
        const made = this.utf16();
        const code = first.length === 1 ? Number(first.codePointAt(0)) : 0;
        made.#first = code > 0 && code < 0x80 ? code : undefined;
        return made;
    }

    /**
     * Bytes that are not UTF-8, and open with no mark of UTF-16 that is read, are read as
     * Windows-1252, as WHATWG's encoding standard reads it. Off unless set: only a format whose old
     * files are Windows-1252, as a bank's exports often are, gains by it.
     */
    windows1252(): Decoding {
        const made = this.#copy();
        made.#windows1252 = true;
        return made;
    }

    /**
     * The line ends a refusal counts its line by, every line end unless set: a reader whose own
     * errors count lines otherwise sets its own, so that a file has one count of its lines whichever
     * reader finds the fault.
     */
    ends(ends: Ends): Decoding {
        const made = this.#copy();
        made.#ends = ends;
        return made;
    }

    /** The same reading, to be changed and handed back in this one's place. */
    #copy(): Decoding {
        const made = new Decoding(this.#most);
        made.#ends = this.#ends;
        made.#utf16 = this.#utf16;
        made.#first = this.#first;
        made.#windows1252 = this.#windows1252;
        return made;
    }

    /** The most bytes it reads. */
    most(): number {
        return this.#most;
    }

    /**
     * `bytes` read as text, as the steps above say.
     *
     * @throws {DecodeError} `too_large` where there are more than {@link Decoding.most} bytes,
     *     `not_utf8` where bytes read as UTF-8 are not, `lone_surrogate` for half of a UTF-16
     *     surrogate pair without its other half, and `odd_length` for UTF-16 whose last byte is half
     *     a code unit; each but the first says where, at the first fault
     */
    decode(bytes: Uint8Array): Decoded {
        if (bytes.length > this.#most) {
            throw DecodeError.tooLarge(this.#most);
        }
        const utf16 = this.#utf16Of(bytes);
        if (utf16 !== undefined) {
            return this.#utf16From(bytes, ...utf16);
        }
        const mark = UTF8_MARK.every((byte, at) => bytes[at] === byte) ? UTF8_MARK.length : 0;
        const body = bytes.subarray(mark);
        const text = textOf(body);
        if (text !== undefined) {
            return new Decoded(text, 'utf-8', mark);
        }
        if (this.#windows1252) {
            return new Decoded(Array.from(bytes, windows1252).join(''), 'windows-1252', 0);
        }
        const read = validUpTo(body);
        const line = lineIn(body.subarray(0, read), this.#ends, read);
        throw DecodeError.at('not_utf8', new Place(mark + read, line));
    }

    /**
     * The encoding and the length of the mark of UTF-16 that `bytes` open with, or that their first
     * character tells, where either is read.
     */
    #utf16Of(bytes: Uint8Array): [Encoding, number] | undefined {
        if (!this.#utf16) {
            return undefined;
        }
        const [one, two] = bytes;
        if (one === 0xff && two === 0xfe) {
            return ['utf-16le', 2];
        }
        if (one === 0xfe && two === 0xff) {
            return ['utf-16be', 2];
        }
        // Where no first character is named, only bytes that are none at all open with nothing.
        if (one === this.#first && two === 0) {
            return ['utf-16le', 0];
        }
        if (this.#first !== undefined && one === 0 && two === this.#first) {
            return ['utf-16be', 0];
        }
        return undefined;
    }

    /** `bytes` after a mark of `mark` bytes, read as UTF-16 in the byte order of `encoding`. */
    #utf16From(bytes: Uint8Array, encoding: Encoding, mark: number): Decoded {
        const body = bytes.subarray(mark);
        const high = encoding === 'utf-16be' ? 0 : 1;
        const unit = (at: number) => (Number(body[at + high]) << 8) | Number(body[at + 1 - high]);
        let text = '';
        // How many bytes of the body the text so far was read from.
        let read = 0;
        while (read + 1 < body.length) {
            const first = unit(read);
            const second = read + 3 < body.length ? unit(read + 2) : undefined;
            const leads = first >= 0xd800 && first <= 0xdbff;
            const pairs = leads && second !== undefined && second >= 0xdc00 && second <= 0xdfff;
            if (!pairs && first >= 0xd800 && first <= 0xdfff) {
                throw DecodeError.at('lone_surrogate', this.#place(text, mark + read));
            }
            text += pairs ? String.fromCharCode(first, second) : String.fromCharCode(first);
            read += pairs ? 4 : 2;
        }
        if (read < body.length) {
            throw DecodeError.at('odd_length', this.#place(text, mark + read));
        }
        return new Decoded(text, encoding, mark);
    }

    /** The place of a fault at byte `at` of the bytes, on the line the text read before it ends on. */
    #place(before: string, at: number): Place {
        const written = utf8(before);
        return new Place(at, lineIn(written, this.#ends, written.length));
    }
}
