// What this package answers for a vector of `vectors/encoding/`, whose shapes are written at the
// head of `crates/lunarlight-encoding/tests/vectors.rs`. The kind of a case is the two directories
// it is below, which `cases.ts` hands over as `kind`. A reader that refuses answers `null`.

import { type Fields, base64Bytes, fields, hexBytes, number, text } from '../../tools/vectors.ts';
import {
    FORM_KEPT,
    UNRESERVED,
    base64,
    base64Bcrypt,
    base64Unpadded,
    base64url,
    base64urlPadded,
    fromBase64,
    fromBase64Bcrypt,
    fromBase64Into,
    fromBase64Unpadded,
    fromBase64url,
    fromBase64urlInto,
    fromBase64urlPadded,
    fromHex,
    fromLenientBase64,
    fromLowerHex,
    hex,
    hexUpper,
    percentDecode,
    percentEncode,
    percentForm,
} from '../src/index.ts';

/** The choices of a spelling of base64 a vector may make. */
const SPELLINGS = ['url', 'unpadded', 'bcrypt'] as const;

/** A choice of a vector, which is `false` where it is left out. */
function chosen(value: unknown): boolean {
    if (value !== undefined && typeof value !== 'boolean') {
        throw new TypeError(`${JSON.stringify(value)} is no choice`);
    }
    return value === true;
}

/** What a reader read, written by `write`, or `null` where it refused. */
function nothingOr(read: Uint8Array | undefined, write: (bytes: Uint8Array) => string): unknown {
    return read === undefined ? null : write(read);
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'base64/encode': {
            const { hex: written, ...spelling } = fields(rest, ['hex', ...SPELLINGS]);
            const { url, unpadded, bcrypt } = spelling;
            const held = hexBytes(written);
            if (chosen(bcrypt)) {
                return base64Bcrypt(held);
            }
            if (chosen(url)) {
                return chosen(unpadded) ? base64url(held) : base64urlPadded(held);
            }
            return chosen(unpadded) ? base64Unpadded(held) : base64(held);
        }
        case 'base64/decode': {
            const { text: written, ...spelling } = fields(rest, ['text', ...SPELLINGS]);
            const { url, unpadded, bcrypt } = spelling;
            const asked = text(written);
            if (chosen(bcrypt)) {
                return nothingOr(fromBase64Bcrypt(asked), hex);
            }
            const bare = chosen(unpadded);
            if (chosen(url)) {
                return nothingOr(bare ? fromBase64url(asked) : fromBase64urlPadded(asked), hex);
            }
            return nothingOr(bare ? fromBase64Unpadded(asked) : fromBase64(asked), hex);
        }
        case 'base64/decode-into': {
            const { text: written, room, url } = fields(rest, ['text', 'room', 'url']);
            // The room is filled with a byte no case expects first, so a length answered past what
            // was written shows.
            const lent = new Uint8Array(number(room)).fill(0xa5);
            const into = chosen(url) ? fromBase64urlInto : fromBase64Into;
            const length = into(text(written), lent);
            return length === undefined ? null : hex(lent.subarray(0, length));
        }
        case 'base64/lenient': {
            const { text: written } = fields(rest, ['text']);
            return nothingOr(fromLenientBase64(text(written)), hex);
        }
        case 'hex/encode': {
            const { base64: written, upper } = fields(rest, ['base64', 'upper']);
            return chosen(upper) ? hexUpper(base64Bytes(written)) : hex(base64Bytes(written));
        }
        case 'hex/decode': {
            const { text: written, lower } = fields(rest, ['text', 'lower']);
            const asked = text(written);
            return nothingOr(chosen(lower) ? fromLowerHex(asked) : fromHex(asked), base64);
        }
        case 'percent/encode': {
            const { text: written, kept, form } = fields(rest, ['text', 'kept', 'form']);
            const base = chosen(form) ? FORM_KEPT : UNRESERVED;
            return percentEncode(text(written), kept === undefined ? '' : text(kept), base);
        }
        case 'percent/form': {
            const { text: written } = fields(rest, ['text']);
            return percentForm(text(written));
        }
        case 'percent/decode': {
            const { text: written } = fields(rest, ['text']);
            return [...percentDecode(text(written))];
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
