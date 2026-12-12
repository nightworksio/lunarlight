// Bytes read from the front, big-endian, each read refused where too few are left.
import { expect, test } from 'vitest';

import { ByteReader } from '../src/index.ts';

/** The refusal of the structure a test reads. */
class Refused extends Error {}

/** A reader of `bytes` that refuses with a {@link Refused}. */
function reader(bytes: Uint8Array<ArrayBuffer>): ByteReader {
    return new ByteReader(bytes, () => {
        throw new Refused('refused');
    });
}

/** Whether `read` was refused. */
function refused(read: () => unknown): boolean {
    try {
        read();
    } catch (error) {
        if (error instanceof Refused) {
            return true;
        }
        throw error;
    }
    return false;
}

test('reads no further than its bytes, and refuses each read that runs out', () => {
    const read = reader(Uint8Array.of(9, 1, 2, 3, 4, 5, 6, 7, 0, 1, 8, 7));
    expect([read.byte(), read.u16(), read.u32()]).toEqual([9, 0x0102, 0x03040506]);
    expect([read.take(0), read.left()]).toEqual([new Uint8Array(), Uint8Array.of(7, 0, 1, 8, 7)]);
    expect(read.take(1)).toEqual(Uint8Array.of(7));
    expect(read.sized()).toEqual(Uint8Array.of(8));
    expect(
        refused(() => {
            read.end();
        }),
    ).toBe(true);
    expect(read.take(1)).toEqual(Uint8Array.of(7));
    expect(
        refused(() => {
            read.end();
        }),
    ).toBe(false);
    expect(refused(() => read.refuse())).toBe(true);
});

test('a read past the end is refused, whatever the buffer holds beyond the bytes read', () => {
    const within = Uint8Array.of(0xff, 1, 2, 3, 0xff).subarray(1, 4);
    for (const read of [
        (from: ByteReader) => from.take(4),
        (from: ByteReader) => from.u32(),
        (from: ByteReader) => [from.u16(), from.u16()],
        (from: ByteReader) => [from.take(3), from.byte()],
        (from: ByteReader) => from.sized(),
    ]) {
        expect(refused(() => read(reader(within)))).toBe(true);
    }
    expect(reader(within).take(3)).toEqual(Uint8Array.of(1, 2, 3));
    expect(reader(Uint8Array.of(0, 1, 2)).sized()).toEqual(Uint8Array.of(2));
    expect(reader(Uint8Array.of(0, 0)).sized()).toEqual(new Uint8Array());
});
