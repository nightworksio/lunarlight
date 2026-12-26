// Bytes a test tells apart by where they stand.

/** The bytes 0 to `length` − 1. */
export function counting(length: number): Uint8Array<ArrayBuffer> {
    return Uint8Array.from({ length }, (_, at) => at);
}
