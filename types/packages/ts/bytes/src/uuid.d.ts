/**
 * The 16 `bytes` as the text of a UUID, in lower case, as RFC 9562 has one written: the one text
 * {@link uuidBytes} reads back to them that no one writes in another case.
 *
 * @throws {RangeError} where there are not 16 of them, which the Rust crate's type does not allow
 */
export declare function uuidText(bytes: Uint8Array): string;
/**
 * The 16 bytes the text of a UUID writes, in either case, or nothing where it is not one. A reader
 * that keeps one spelling of each value compares the text with {@link uuidText} of what this reads.
 */
export declare function uuidBytes(text: string): Uint8Array<ArrayBuffer> | undefined;
