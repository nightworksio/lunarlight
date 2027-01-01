// What the vectors do not ask: each item read as what it is and as nothing else, the bounds set, and
// that the bounds and the words are the Rust crate's.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    CborError,
    Document,
    Item,
    KINDS,
    Limits,
    MOST_BYTES,
    MOST_DEPTH,
    MOST_ITEMS,
    says,
} from '../src/index.ts';

test("the bounds and the kinds are the crate's own", () => {
    const { KINDS: kinds, LIMITS: limits } = tables('cbor');
    expect(limits).toEqual({ bytes: MOST_BYTES, depth: MOST_DEPTH, items: MOST_ITEMS });
    expect(kinds).toEqual(KINDS.map((kind) => [kind, says(kind)]));
});

test('each item answers as what it is and as nothing else', () => {
    // [1, h'02', "c", false, null, [], {}]
    const items = Document.read(Buffer.from('870141026163f4f680a0', 'hex')).root().array() ?? [];
    expect(items).toHaveLength(7);
    const [one, two, c, no, nothing, empty, none] = items;
    expect(one?.integer()?.toNumber()).toBe(1);
    expect([...(two?.bytes() ?? [])]).toEqual([2]);
    expect(c?.text()).toBe('c');
    expect(no?.boolean()).toBe(false);
    expect(nothing?.isNull()).toBe(true);
    expect(empty?.array()).toEqual([]);
    expect(none?.map()?.size).toBe(0);
    for (const item of items) {
        const answers = [
            item.integer() !== undefined,
            item.bytes() !== undefined,
            item.text() !== undefined,
            item.array() !== undefined,
            item.map() !== undefined,
            item.boolean() !== undefined,
            item.isNull(),
        ];
        expect(answers.filter(Boolean)).toHaveLength(1);
    }
    expect([...(c?.raw() ?? [])]).toEqual([0x61, 0x63]);
});

test('a map is looked up by an integer or a text key', () => {
    // {1: 2, 3: -7, -1: 1, "fmt": "none"}
    const map = Document.read(Buffer.from('a401020326200163666d74646e6f6e65', 'hex')).root().map();
    expect(map?.size).toBe(4);
    expect(map?.integer(1)?.integer()?.toNumber()).toBe(2);
    expect(map?.integer(3)?.integer()?.toNumber()).toBe(-7);
    expect(map?.integer(-1n)?.integer()?.toNumber()).toBe(1);
    expect(map?.integer(2)).toBeUndefined();
    for (const none of [1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(map?.integer(none)).toBeUndefined();
    }
    expect(map?.text('fmt')?.text()).toBe('none');
    expect(map?.text('attStmt')).toBeUndefined();
});

test('an integer is a number where one holds it exactly', () => {
    const integer = (hex: string) => Document.read(Buffer.from(hex, 'hex')).root().integer();
    expect(integer('1b001fffffffffffff')?.toNumber()).toBe(Number.MAX_SAFE_INTEGER);
    expect(integer('1b0020000000000000')?.toNumber()).toBeUndefined();
    expect(integer('3b001ffffffffffffe')?.toNumber()).toBe(Number.MIN_SAFE_INTEGER);
    expect(integer('3b001fffffffffffff')?.toNumber()).toBeUndefined();
    expect(integer('3bffffffffffffffff')?.toBigInt()).toBe(-(2n ** 64n));
    expect(integer('20')?.isNegative()).toBe(true);
    expect(integer('00')?.isNegative()).toBe(false);
});

test('the bytes read are a copy, and so is each string handed out', () => {
    const given = Uint8Array.of(0x41, 0x02);
    const document = Document.read(given);
    given[1] = 9;
    const read = document.root().bytes();
    expect([...(read ?? [])]).toEqual([2]);
    read?.fill(7);
    expect([...(document.root().bytes() ?? [])]).toEqual([2]);
});

test("the limits are the reader's own and each is set alone", () => {
    const limits = new Limits();
    expect([limits.mostBytes(), limits.mostDepth(), limits.mostItems()]).toEqual([
        65_536, 16, 4096,
    ]);
    const set = limits.bytes(1).depth(2).items(3);
    expect([set.mostBytes(), set.mostDepth(), set.mostItems()]).toEqual([1, 2, 3]);
    expect(limits.depth(4).items(5).mostBytes()).toBe(65_536);
    expect(() => limits.items(-1)).toThrow(RangeError);
});

test('a refusal says why and where, and nothing of the bytes', () => {
    expect(() => Document.read(Buffer.from('a202000100', 'hex'))).toThrow(
        new CborError('unsorted', 3),
    );
    const refused = new CborError('unsorted', 3);
    expect(refused.message).toBe("a map's key is written before the key it follows, at byte 3");
    expect(refused.name).toBe('CborError');
    expect(refused.most).toBeUndefined();
    const long = new CborError('too_long', undefined, 65_536);
    expect([long.message, long.at, long.most]).toEqual([
        'the CBOR is longer than is read, which is 65536 bytes',
        undefined,
        65_536,
    ]);
});

test('an item no node is holds nothing', () => {
    const item = new Item(new Uint8Array(), [], 3);
    expect(item.isNull()).toBe(true);
    expect(item.raw()).toEqual(new Uint8Array());
});
