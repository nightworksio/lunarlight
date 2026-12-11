// A UUID written as text and read back to its bytes, as the Rust crate `lunarlight-http` writes and
// reads one.

import { hex } from './sha256.ts';

/** The text of a UUID, in either case: five groups of 8, 4, 4, 4 and 12 hexadecimal digits. */
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu;

/**
 * The 16 `bytes` as the text of a UUID, in lower case, as RFC 9562 has one written: the one text
 * {@link uuidBytes} reads back to them that no one writes in another case.
 *
 * @throws {RangeError} where there are not 16 of them, which the Rust crate's type does not allow
 */
export function uuidText(bytes: Uint8Array): string {
    if (bytes.length !== 16) {
        throw new RangeError(`a UUID is 16 bytes, and ${String(bytes.length)} are none`);
    }
    const digits = hex(bytes);
    return `${digits.slice(0, 8)}-${digits.slice(8, 12)}-${digits.slice(12, 16)}-${digits.slice(16, 20)}-${digits.slice(20)}`;
}

/**
 * The 16 bytes the text of a UUID writes, in either case, or nothing where it is not one. A reader
 * that keeps one spelling of each value compares the text with {@link uuidText} of what this reads.
 */
export function uuidBytes(text: string): Uint8Array<ArrayBuffer> | undefined {
    if (!UUID.test(text)) {
        return undefined;
    }
    const digits = text.replaceAll('-', '');
    return Uint8Array.from({ length: 16 }, (_, at) =>
        Number.parseInt(digits.slice(at * 2, at * 2 + 2), 16),
    );
}
