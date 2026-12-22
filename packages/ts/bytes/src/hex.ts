// Whether a text is hexadecimal in lower case alone, as the Rust crate's `is_lower_hex` tells it:
// the one test of it every package calls, so that no two of them can come to take different texts.

/**
 * Whether every character of `text` is a hexadecimal digit in lower case, as a digest's and a
 * commit's names are written and W3C Trace Context writes a `traceparent`'s fields: where a value
 * has one spelling, a digit in upper case is another value's, or none. An empty text is, as it
 * holds no other; a caller that wants a length asks for it beside.
 */
export function isLowerHex(text: string): boolean {
    return /^[0-9a-f]*$/u.test(text);
}
