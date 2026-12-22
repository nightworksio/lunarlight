/**
 * `text` written as a JSON string, quotes included, as `JSON.stringify` writes one and the Rust
 * crate writes a canonical document's: the quote, the backslash and the control characters
 * escaped, those with a short escape by it and the rest as `\u` with lower-case hex, and every
 * other character as it is. Half of a pair of surrogates, which Rust's text cannot hold, is
 * written as its `\u` escape, so the string stays JSON.
 */
export declare function quoted(text: string): string;
/**
 * The double `value` as ECMAScript's `Number.prototype.toString` writes it, which is how
 * `JSON.stringify` and RFC 8785 write a number: its shortest digits that read back as it, in
 * exponent form from `1e+21` up and from `1e-7` down, and `0` for either zero, as the Rust crate's
 * `number` writes it. Nothing for a value that is no number or is infinite, which JSON writes no
 * number for. A writer of a format that every language must write alike takes it from here.
 */
export declare function number(value: number): string | undefined;
