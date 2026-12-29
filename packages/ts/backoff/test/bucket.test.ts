import { expect, test } from 'vitest';

import { Bucket, MOST_INSTANT, Rate, UnreadableBucket } from '../src/index.ts';

const T = 1_800_000_000_000;

test('a rate is one request each interval unless it is given a burst', () => {
    expect(new Rate(1000)).toEqual(new Rate(1000, 1));
    expect(new Rate(1000, 4).burst).toBe(4);
    expect(new Rate(1000, 4).every).toBe(1000);
    expect(Rate.UNPACED).toEqual(new Rate(0, 1));
});

test('a rate is whole milliseconds and a burst a count of 32 bits', () => {
    expect(() => new Rate(1.5)).toThrow(
        'an interval is a count of milliseconds from 0 to 9007199254740991, not 1.5',
    );
    expect(() => new Rate(-1)).toThrow(RangeError);
    expect(() => new Rate(1000, 2 ** 32)).toThrow(
        'a burst is a count from 0 to 4294967295, not 4294967296',
    );
    expect(() => new Rate(1000, -1)).toThrow(RangeError);
    expect(() => new Rate(1000, 0.5)).toThrow(RangeError);
    expect(new Rate(1000, 2 ** 32 - 1).burst).toBe(2 ** 32 - 1);
    expect(new Rate(Number.MAX_SAFE_INTEGER).every).toBe(Number.MAX_SAFE_INTEGER);
});

test('a bucket lets its burst through and then one each interval', () => {
    const rate = new Rate(1000, 2);
    const first = Bucket.FULL.take(rate, T);
    expect(first).toMatchObject({ admitted: true, remaining: 1, wait: 0, fullIn: 1000 });
    expect(Bucket.FULL.fullAt).toBe(0);
    const second = first.bucket.take(rate, T);
    expect(second.bucket.fullAt).toBe(T + 2000);
    expect(JSON.stringify(second.bucket)).toBe(`{"full_at_ms":${T + 2000}}`);
    const refused = second.bucket.take(rate, T);
    expect(refused).toMatchObject({ admitted: false, remaining: 0, wait: 1000, fullIn: 2000 });
    expect(refused.bucket).toBe(second.bucket);
    expect(second.bucket.take(rate, T + 1000).admitted).toBe(true);
});

test('a peek answers as a take would and keeps the bucket', () => {
    const rate = new Rate(1000, 2);
    const peeked = Bucket.FULL.peek(rate, T, 2);
    const taken = Bucket.FULL.take(rate, T, 2);
    expect({ ...peeked, bucket: undefined }).toEqual({ ...taken, bucket: undefined });
    expect(peeked.bucket).toBe(Bucket.FULL);
    expect(taken.bucket.fullAt).toBe(T + 2000);
    expect(Bucket.FULL.peek(rate, T).remaining).toBe(1);
});

test('a cost past the burst never goes, and a cost is a count of 32 bits', () => {
    const rate = new Rate(1000, 5);
    expect(Bucket.FULL.take(rate, T, 6)).toMatchObject({
        admitted: false,
        remaining: 5,
        wait: undefined,
    });
    expect(() => Bucket.FULL.take(rate, T, -1)).toThrow(
        'a cost is a count from 0 to 4294967295, not -1',
    );
    expect(() => Bucket.FULL.peek(rate, T, 1.5)).toThrow(RangeError);
    expect(() => Bucket.FULL.giveBack(rate, 2 ** 32)).toThrow(
        new RangeError('a cost is a count from 0 to 4294967295, not 4294967296'),
    );
});

test('a rate that paces nothing lets everything through and keeps the bucket', () => {
    const rate = new Rate(0, 3);
    const taken = Bucket.FULL.take(rate, T, 1000);
    expect(taken).toEqual({
        admitted: true,
        remaining: 3,
        wait: 0,
        fullIn: 0,
        bucket: Bucket.FULL,
    });
    expect(Bucket.FULL.take(Rate.UNPACED, T, 7).remaining).toBe(1);
});

test('requests given back fill the bucket, never past full', () => {
    const rate = new Rate(1000, 2);
    const emptied = Bucket.FULL.take(rate, T, 2).bucket;
    expect(emptied.giveBack(rate, 1).fullAt).toBe(T + 1000);
    expect(Bucket.FULL.take(rate, 5000, 2).bucket.giveBack(rate, 100).fullAt).toBe(0);
    expect(emptied.giveBack(rate, 0)).toEqual(emptied);
});

test('the time is whole milliseconds, held to 1970 and the latest instant', () => {
    const rate = new Rate(1000);
    expect(Bucket.FULL.take(rate, -5000).bucket.fullAt).toBe(1000);
    expect(() => Bucket.FULL.take(rate, 1.5)).toThrow(RangeError);
    const latest = Bucket.FULL.take(new Rate(1000, 3), MOST_INSTANT + 1);
    expect(latest).toMatchObject({ admitted: true, remaining: 3, fullIn: 0 });
    expect(latest.bucket.fullAt).toBe(MOST_INSTANT);
});

test('a kept bucket is read from an object holding its instant and nothing else', () => {
    expect(Bucket.from({ full_at_ms: 42 }).fullAt).toBe(42);
    expect(Bucket.from({ full_at_ms: MOST_INSTANT }).fullAt).toBe(MOST_INSTANT);
    expect(Bucket.from(JSON.parse(JSON.stringify(Bucket.FULL)))).toEqual(Bucket.FULL);
    for (const [kept, said] of [
        [null, 'a kept bucket is an object'],
        [[1], 'a kept bucket is an object'],
        [1, 'a kept bucket is an object'],
        [{}, 'a kept bucket holds full_at_ms and nothing else'],
        [{ full_at_ms: 1, more: 2 }, 'a kept bucket holds full_at_ms and nothing else'],
        [{ more: 2 }, 'a kept bucket holds full_at_ms and nothing else'],
        [{ full_at_ms: -1 }, `full_at_ms is an instant from 0 to ${MOST_INSTANT}, not -1`],
        [{ full_at_ms: MOST_INSTANT + 1 }, `full_at_ms is an instant from 0 to ${MOST_INSTANT}`],
        [{ full_at_ms: '1' }, `full_at_ms is an instant from 0 to ${MOST_INSTANT}, not 1`],
    ] as const) {
        expect(() => Bucket.from(kept)).toThrow(said);
        expect(() => Bucket.from(kept)).toThrow(UnreadableBucket);
    }
    expect(new UnreadableBucket('x').kind).toBe('unreadable');
});

test('a turn is never refused, waits until the bucket holds it, and keeps the bucket it was', () => {
    const rate = new Rate(1000, 2);
    let bucket = Bucket.FULL;
    const waits: number[] = [];
    for (let at = 0; at < 4; at++) {
        const [wait, after] = bucket.turn(rate, T);
        waits.push(wait);
        bucket = after;
    }
    expect(waits).toEqual([0, 0, 1000, 2000]);
    expect(bucket.fullAt).toBe(T + 4000);
    expect(Bucket.FULL.fullAt).toBe(0);
    const [quiet, filled] = bucket.turn(rate, T + 10_000);
    expect([quiet, filled.fullAt]).toEqual([0, T + 11_000]);
    const [unpaced, same] = bucket.turn(Rate.UNPACED, T);
    expect(unpaced).toBe(0);
    expect(same).toBe(bucket);
    const [far, latest] = Bucket.from({ full_at_ms: MOST_INSTANT }).turn(rate, 0);
    expect([far, latest.fullAt]).toEqual([MOST_INSTANT - 2000, MOST_INSTANT]);
});
