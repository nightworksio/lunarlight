import { expect, test } from 'vitest';

import {
    ByteRange,
    ByteRangeError,
    ByteRanges,
    ContentRange,
    MOST_RANGES,
    Part,
    PartError,
    rangeAnswer,
    rangeReceived,
} from '../src/index.ts';

const U64 = 18_446_744_073_709_551_615n;

function answered(status: number, contentRange?: string) {
    const headers = contentRange === undefined ? [] : [['Content-Range', contentRange] as const];
    return { status, headers, body: '' };
}

test('a range is made as a reader asks for one', () => {
    expect(ByteRange.startingAt(1024n).toString()).toBe('1024-');
    expect(ByteRange.span(100n, 149n)?.toString()).toBe('100-149');
    expect(ByteRange.span(5n, 5n)?.toString()).toBe('5-5');
    expect(ByteRange.span(5n, 4n)).toBeUndefined();
    expect(ByteRange.reading(100n, 50n)?.toString()).toBe('100-149');
    expect(ByteRange.reading(7n, 1n)?.toString()).toBe('7-7');
    expect(ByteRange.reading(7n, 0n)).toBeUndefined();
    expect(ByteRange.reading(U64, 2n)).toBeUndefined();
    expect(ByteRange.reading(U64, 1n)?.last()).toBe(U64);
    expect(ByteRange.suffix(500n)?.toString()).toBe('-500');
    expect(ByteRange.suffix(0n)).toBeUndefined();
});

test('a position past what 64 bits count, or below 0, is no position', () => {
    expect(() => ByteRange.startingAt(-1n)).toThrow(RangeError);
    expect(() => ByteRange.span(0n, U64 + 1n)).toThrow(RangeError);
    expect(() => ByteRange.suffix(U64 + 1n)).toThrow(RangeError);
    expect(() => Part.of(-1n, 0n)).toThrow(RangeError);
    expect(() => ContentRange.unsatisfied(-1n)).toThrow(RangeError);
});

test('a range says what it names', () => {
    const from = ByteRange.startingAt(3n);
    expect([from.first(), from.last(), from.suffixLength()]).toEqual([3n, undefined, undefined]);
    const span = ByteRange.span(3n, 9n);
    expect([span?.first(), span?.last(), span?.suffixLength()]).toEqual([3n, 9n, undefined]);
    const suffix = ByteRange.suffix(4n);
    expect([suffix?.first(), suffix?.last(), suffix?.suffixLength()]).toEqual([
        undefined,
        undefined,
        4n,
    ]);
});

test('a range reads the part of a whole that is there', () => {
    const part = (range: ByteRange | undefined, length: bigint) => {
        const within = range?.within(length);
        return within === undefined ? undefined : [within.first(), within.last()];
    };
    expect(part(ByteRange.startingAt(10n), 100n)).toEqual([10n, 99n]);
    expect(part(ByteRange.startingAt(100n), 100n)).toBeUndefined();
    expect(part(ByteRange.span(90n, 199n), 100n)).toEqual([90n, 99n]);
    expect(part(ByteRange.span(100n, 199n), 100n)).toBeUndefined();
    expect(part(ByteRange.suffix(10n), 100n)).toEqual([90n, 99n]);
    expect(part(ByteRange.suffix(500n), 100n)).toEqual([0n, 99n]);
    expect(part(ByteRange.suffix(1n), 0n)).toBeUndefined();
});

test('a part counts its bytes, up to what 64 bits count', () => {
    expect(Part.of(10n, 19n)?.length()).toBe(10n);
    expect(Part.of(5n, 5n)?.length()).toBe(1n);
    expect(Part.of(0n, U64)?.length()).toBe(U64);
    expect(Part.of(6n, 5n)).toBeUndefined();
});

test('ranges are made of one at least and no more than are read', () => {
    const most = Array.from({ length: MOST_RANGES }, () => ByteRange.startingAt(0n));
    expect(ByteRanges.of(most)?.ranges()).toHaveLength(MOST_RANGES);
    expect(ByteRanges.of([...most, ByteRange.startingAt(0n)])).toBeUndefined();
    expect(ByteRanges.of([])).toBeUndefined();
    const one = ByteRange.suffix(3n);
    expect(one === undefined ? undefined : ByteRanges.one(one).toString()).toBe('bytes=-3');
    expect(ByteRanges.read('bytes=1-2,5-').ranges()).toEqual([
        ByteRange.span(1n, 2n),
        ByteRange.startingAt(5n),
    ]);
});

test('a content range is made only where its whole holds its part', () => {
    const part = Part.of(0n, 99n);
    if (part === undefined) {
        throw new Error('0-99 is a part');
    }
    expect(ContentRange.of(part, 100n)?.toString()).toBe('bytes 0-99/100');
    expect(ContentRange.of(part)?.toString()).toBe('bytes 0-99/*');
    expect(ContentRange.of(part, 99n)).toBeUndefined();
    expect(ContentRange.unsatisfied(7n).toString()).toBe('bytes */7');
});

test('a server answers a range only to one get whose range reads', () => {
    expect(rangeAnswer('GET', [['Range', 'bytes=0-9']], 100n).contentRange?.toString()).toBe(
        'bytes 0-9/100',
    );
    expect(rangeAnswer('GET', [['Range', 'bytes=0-9,20-29']], 100n).status).toBe(200);
    expect(rangeAnswer('GET', [['Range', 'bytes=200-']], 100n).status).toBe(416);
    expect(rangeAnswer('HEAD', [['Range', 'bytes=0-9']], 100n).status).toBe(200);
    expect(rangeAnswer('GET', [['Range', 'bytes=9-0']], 100n).status).toBe(200);
});

test('what came back is held to what was asked', () => {
    const asked = ByteRange.reading(100n, 50n);
    expect(rangeReceived(undefined, answered(200))).toBe('whole');
    expect(rangeReceived(asked, answered(206, 'bytes 100-149/1000')).toString()).toBe(
        'bytes 100-149/1000',
    );
    expect(() => rangeReceived(undefined, answered(206, 'bytes 0-1/2'))).toThrow(
        new PartError('partial'),
    );
    expect(() => rangeReceived(asked, answered(200))).toThrow(new PartError('whole'));
    expect(() => rangeReceived(asked, answered(416, 'bytes */10'))).toThrow(
        new PartError('unsatisfiable'),
    );
    expect(() => rangeReceived(asked, answered(206, 'bytes 0-1'))).toThrow(
        new PartError('content_range'),
    );
    expect(() => rangeReceived(asked, answered(206, 'bytes 101-149/1000'))).toThrow(
        new PartError('other_part'),
    );
});

test('each refusal is named and says its rule, never the field', () => {
    const refused = new ByteRangeError('too_many', 4);
    expect([refused.name, refused.kind, refused.at]).toEqual(['ByteRangeError', 'too_many', 4]);
    expect(refused.message).toBe('a Range names more ranges than are read, at byte 4');
    const other = new PartError('other_part');
    expect([other.name, other.kind]).toEqual(['PartError', 'other_part']);
    expect(other.message).toBe('the part that came back is not the part asked for');
    expect(() => ByteRanges.read('bytes=secret')).toThrow(new ByteRangeError('malformed', 6));
});
