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
    expect(read.countedU16()).toEqual(Uint8Array.of(8));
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

test('eight bytes are a u64 most significant first, held whole', () => {
    const read = reader(Uint8Array.of(1, 2, 3, 4, 5, 6, 7, 8, 0xff));
    expect(read.u64()).toBe(0x0102030405060708n);
    expect(refused(() => read.u64())).toBe(true);
    expect(read.left()).toEqual(Uint8Array.of(0xff));
    expect(reader(new Uint8Array(8).fill(0xff)).u64()).toBe(2n ** 64n - 1n);
    const within = Uint8Array.of(0xff, 0, 0, 0, 0, 0, 0, 0, 2, 0xff).subarray(1, 9);
    expect(reader(within).u64()).toBe(2n);
});

test('a read past the end is refused, whatever the buffer holds beyond the bytes read', () => {
    const within = Uint8Array.of(0xff, 1, 2, 3, 0xff).subarray(1, 4);
    for (const read of [
        (from: ByteReader) => from.take(4),
        (from: ByteReader) => from.u32(),
        (from: ByteReader) => [from.u16(), from.u16()],
        (from: ByteReader) => [from.take(3), from.byte()],
        (from: ByteReader) => from.countedU16(),
        (from: ByteReader) => [from.take(1), from.countedU8()],
    ]) {
        expect(refused(() => read(reader(within)))).toBe(true);
    }
    expect(reader(within).take(3)).toEqual(Uint8Array.of(1, 2, 3));
    expect(reader(Uint8Array.of(0, 1, 2)).countedU16()).toEqual(Uint8Array.of(2));
    expect(reader(Uint8Array.of(0, 0)).countedU16()).toEqual(new Uint8Array());
});

test('a length no structure holds is refused, and takes nothing', () => {
    const read = reader(Uint8Array.of(1, 2, 3));
    for (const length of [-1, -3, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(refused(() => read.take(length))).toBe(true);
    }
    expect(read.left()).toEqual(Uint8Array.of(1, 2, 3));
    expect(read.take(3)).toEqual(Uint8Array.of(1, 2, 3));
});

test('a field one byte counts is its length and that many', () => {
    const read = reader(Uint8Array.of(2, 5, 6, 3));
    expect(read.countedU8()).toEqual(Uint8Array.of(5, 6));
    expect(read.left()).toEqual(Uint8Array.of(3));
    expect(reader(Uint8Array.of(0, 4)).countedU8()).toEqual(new Uint8Array());
    expect(refused(() => reader(new Uint8Array()).countedU8())).toBe(true);
});

test('a field cut short takes not even its length', () => {
    const one = reader(Uint8Array.of(3, 1, 2));
    expect(refused(() => one.countedU8())).toBe(true);
    expect(one.left()).toEqual(Uint8Array.of(3, 1, 2));
    const two = reader(Uint8Array.of(0, 3, 1, 2));
    expect(refused(() => two.countedU16())).toBe(true);
    expect(two.left()).toEqual(Uint8Array.of(0, 3, 1, 2));
    expect(refused(() => reader(Uint8Array.of(0)).countedU16())).toBe(true);
    expect(two.take(1)).toEqual(Uint8Array.of(0));
});

test('a field two bytes count reads its length big-endian, wherever its bytes start', () => {
    const within = Uint8Array.of(0xff, 1, 0, ...new Uint8Array(256), 0xff).subarray(1, 259);
    expect(reader(within).countedU16()).toEqual(new Uint8Array(256));
    expect(refused(() => reader(within.subarray(0, 257)).countedU16())).toBe(true);
});
