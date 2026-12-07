// A string written as JSON.

/**
 * `text` written as a JSON string, quotes included, as `JSON.stringify` writes one and the Rust
 * crate writes a canonical document's: the quote, the backslash and the control characters
 * escaped, those with a short escape by it and the rest as `\u` with lower-case hex, and every
 * other character as it is. Half of a pair of surrogates, which Rust's text cannot hold, is
 * written as its `\u` escape, so the string stays JSON.
 */
export function quoted(text: string): string {
    return JSON.stringify(text);
}
