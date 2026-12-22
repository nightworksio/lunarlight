import { type Bytes, RefusedAt } from '../../bytes/src/index.ts';
/** The unreserved characters (RFC 3986, section 2.3), which mean the same escaped or not. */
export declare const UNRESERVED = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
/**
 * What a form keeps, as the WHATWG URL standard writes `application/x-www-form-urlencoded`: letters,
 * digits and `*-._`, and not `~`. A form writes a space as `+`, which is the caller's to do: the
 * encoder escapes it.
 */
export declare const FORM_KEPT = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789*-._";
/** What makes a text unreadable to {@link percentDecodeText}, by its name in every language. */
export type PercentKind = 'escape' | 'text';
/**
 * Why a text could not be decoded, and the byte it is at: never the text, as a value in a URL may
 * be a credential.
 */
export declare class PercentError extends RefusedAt<PercentKind> {
    readonly name = "PercentError";
    /** @internal */
    constructor(kind: PercentKind, at: number);
}
/**
 * `bytes`, or a text's UTF-8, with every byte but the characters of `base`, the unreserved ones or a
 * form's, and the ASCII characters of `kept` written as `%` and two upper-case hexadecimal digits.
 * A character past ASCII is not kept.
 *
 * A `%` in `kept` is for a text that is escaped already, such as a link a service wrote: a `%`
 * that starts an escape, two hexadecimal digits after it, is kept with them, its digits in the case
 * they are in, so the escape is not escaped again, and a `%` that starts none is written `%25`.
 */
export declare function percentEncode(bytes: Uint8Array | string, kept?: string, base?: string): string;
/**
 * Whether `value` can be a whole segment of a path, written by {@link percentEncode}: it is not
 * empty, `.` or `..`, which a URL reads as no segment or as climbing out of one, however it is
 * encoded.
 */
export declare function isSegmentValue(value: string): boolean;
/**
 * `bytes`, or a text's UTF-8, as a form writes a value, as the WHATWG URL standard writes
 * `application/x-www-form-urlencoded`: what {@link FORM_KEPT} keeps as it is, a space as `+`, and
 * every other byte escaped, a `+` among them.
 */
export declare function percentForm(bytes: Uint8Array | string): string;
/**
 * The name and the value of each field of `written`, a form, a query or the body a form was sent in,
 * in the order they are written and decoded as the URL Standard decodes them: `+` is a space, `%2F`
 * its byte, and what is then no UTF-8 is U+FFFD. A field without `=` has an empty value, and
 * nothing between two `&` is no field.
 */
export declare function formFields(written: string | Uint8Array): [string, string][];
/**
 * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
 * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
 * `text` may be bytes, which need be no UTF-8, as a body a form was sent in.
 */
export declare function percentDecode(text: string | Uint8Array): Bytes;
/**
 * The text `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte they
 * name: a {@link PercentError} at a `%` without two hexadecimal digits after it, or at the first byte
 * of the text whose decoding is no UTF-8.
 */
export declare function percentDecodeText(text: string): string;
