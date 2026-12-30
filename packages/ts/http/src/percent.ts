// Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
// writes and reads it: the encoding package's encoder and decoder over bytes, which every part of a
// URL is written and read alike with, and beside them the decoder that answers a text or says
// where it is none, and a form's fields. Neither decoder reads `+` as a space: that is a form's
// rule, not a URL's.

import { lossy, RefusedAt, utf8, validUpTo } from '@nightworksio/lunarlight-shared';
import { percentDecode } from '@nightworksio/lunarlight-encoding';

export {
    FORM_KEPT,
    UNRESERVED,
    percentDecode,
    percentEncode,
    percentForm,
} from '@nightworksio/lunarlight-encoding';

/** A `%` that starts no escape: no two hexadecimal digits, in either case, are after it. */
const NO_ESCAPE = /%(?![0-9A-Fa-f]{2})/u;

/** What makes a text unreadable to {@link percentDecodeText}, by its name in every language. */
export type PercentKind = 'escape' | 'text';

const SAYS: Readonly<Record<PercentKind, string>> = {
    escape: 'a `%` is not followed by two hexadecimal digits',
    text: 'what the text decodes to is not UTF-8',
};

/**
 * Why a text could not be decoded, and the byte it is at: never the text, as a value in a URL may
 * be a credential.
 */
export class PercentError extends RefusedAt<PercentKind> {
    override readonly name = 'PercentError';

    /** @internal */
    constructor(kind: PercentKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/**
 * Whether `value` can be a whole segment of a path, written by {@link percentEncode}: it is not
 * empty, `.` or `..`, which a URL reads as no segment or as climbing out of one, however it is
 * encoded.
 */
export function isSegmentValue(value: string): boolean {
    return value !== '' && value !== '.' && value !== '..';
}

/**
 * The name and the value of each field of `written`, a form, a query or the body a form was sent in,
 * in the order they are written and decoded as the URL Standard decodes them: `+` is a space, `%2F`
 * its byte, and what is then no UTF-8 is U+FFFD. A field without `=` has an empty value, and
 * nothing between two `&` is no field.
 */
export function formFields(written: string | Uint8Array): [string, string][] {
    // The form is cut where it is written and each part decoded as its bytes: a decoder of text
    // would replace half a character that the other half follows encoded.
    const bytes = typeof written === 'string' ? utf8(written) : written;
    const fields: [string, string][] = [];
    for (let at = 0; ;) {
        const ampersand = bytes.indexOf(0x26, at);
        const end = ampersand === -1 ? bytes.length : ampersand;
        const field = bytes.subarray(at, end);
        if (field.length > 0) {
            const equals = field.indexOf(0x3d);
            fields.push(
                equals < 0
                    ? [formDecoded(field), '']
                    : [
                          formDecoded(field.subarray(0, equals)),
                          formDecoded(field.subarray(equals + 1)),
                      ],
            );
        }
        if (end === bytes.length) {
            return fields;
        }
        at = end + 1;
    }
}

/** `part` with `+` as a space and each `%2F` as its byte, as UTF-8. */
function formDecoded(part: Uint8Array): string {
    // A `+` an escape names is read after this, and so stays one.
    return lossy(percentDecode(part.map((byte) => (byte === 0x2b ? 0x20 : byte))));
}

/**
 * The text `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte they
 * name: a {@link PercentError} at a `%` without two hexadecimal digits after it, or at the first byte
 * of the text whose decoding is no UTF-8.
 */
export function percentDecodeText(text: string): string {
    const broken = NO_ESCAPE.exec(text);
    if (broken !== null) {
        // The byte it is at, as every language counts it.
        throw new PercentError('escape', utf8(text.slice(0, broken.index)).length);
    }
    const written = utf8(text);
    const bytes = percentDecode(written);
    const valid = validUpTo(bytes);
    if (valid < bytes.length) {
        throw new PercentError('text', writtenAt(written, valid));
    }
    // Every byte is part of a whole character, so nothing is replaced.
    return lossy(bytes);
}

/** What {@link percentDecodeText} reads of `text`, or nothing where it reads none. */
export function percentDecoded(text: string): string | undefined {
    try {
        return percentDecodeText(text);
    } catch {
        return undefined;
    }
}

/**
 * Where in `written`, whose every `%` starts an escape, the decoded byte at `index` is written: each
 * byte decoded before it is one byte of `written`, or the three of the escape that names it.
 */
function writtenAt(written: Uint8Array, index: number): number {
    let at = 0;
    for (let left = index; left > 0; left -= 1) {
        at += written[at] === 0x25 ? 3 : 1;
    }
    return at;
}
