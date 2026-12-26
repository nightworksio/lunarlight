import { expect, test } from 'vitest';

import { parse } from '@nightworksio/lunarlight-json';

import { Limits } from '../src/index.ts';

/** Every bound of `limits`, in the order the setters are declared. */
function bounds(limits: Limits): number[] {
    return [
        limits.mostBytes(),
        limits.mostDepth(),
        limits.mostEntries(),
        limits.mostPage(),
        limits.mostName(),
        limits.mostUri(),
        limits.mostPending(),
        limits.mostBatch(),
        limits.mostEvents(),
        limits.mostHeld(),
    ];
}

test('the default limits are the constants', () => {
    expect(bounds(new Limits())).toEqual([
        4 * 1024 * 1024,
        128,
        1024,
        100,
        128,
        2048,
        64,
        64,
        256,
        1024 * 1024,
    ]);
    expect(bounds(new Limits({}))).toEqual(bounds(new Limits()));
});

test('each setter sets its own bound and no other', () => {
    const limits = new Limits()
        .bytes(1)
        .depth(2)
        .entries(3)
        .page(4)
        .name(5)
        .uri(6)
        .pending(7)
        .batch(8)
        .events(9)
        .held(10);
    expect(bounds(limits)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(bounds(new Limits({ uri: 6, held: 10 }))).toEqual([
        4 * 1024 * 1024,
        128,
        1024,
        100,
        128,
        6,
        64,
        64,
        256,
        10,
    ]);
    const base = new Limits();
    base.bytes(1);
    expect(base.mostBytes()).toBe(4 * 1024 * 1024);
});

test('a page of none holds one', () => {
    expect(new Limits().page(0).mostPage()).toBe(1);
    expect(new Limits().page(1).mostPage()).toBe(1);
    expect(new Limits().page(2).mostPage()).toBe(2);
    expect(new Limits({ page: 0 }).mostPage()).toBe(1);
    expect(new Limits().entries(0).mostEntries()).toBe(0);
});

test('a bound that is no count is refused', () => {
    expect(() => new Limits().bytes(-1)).toThrow(new RangeError('a limit is a count, not -1'));
    expect(() => new Limits().page(1.5)).toThrow(RangeError);
    expect(() => new Limits({ held: Number.NaN })).toThrow(RangeError);
});

test('a message is read within the bytes and the depth', () => {
    const json = new Limits().bytes(8).depth(1).json();
    expect(parse('[1,2,3]', json).root().kind).toBe('array');
    expect(() => parse('[1,2,3,4]', json)).toThrow('longer than 8 bytes');
    expect(() => parse('[[1]]', json)).toThrow('deeper than 1');
});
