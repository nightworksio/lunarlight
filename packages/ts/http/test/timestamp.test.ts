// An RFC 3339 timestamp, read to the nanosecond as the Rust crate reads one.
import { expect, test } from 'vitest';

import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP, timestamp } from '../src/index.ts';

test('a timestamp is read to the nanosecond as the Rust crate reads one', () => {
    for (const [text, moment] of [
        ['1970-01-01T00:00:00Z', [0, 0]],
        ['1969-12-31T23:59:59.25Z', [-1, 250_000_000]],
        ['2026-01-01T00:00:00,123456789+01', [1_767_222_000, 123_456_789]],
        ['2026-01-01T00:00:60Z', [1_767_225_659, 0]],
        ['-009999-01-02T01:59:59Z', [EARLIEST_TIMESTAMP, 0]],
        ['-009999-01-01T00:00:00-25:59:59', [EARLIEST_TIMESTAMP, 0]],
        ['9999-12-30T22:00:00.999999999Z', [LATEST_TIMESTAMP, 999_999_999]],
        ['2026-01-01T00:00:00Z[Europe/Amsterdam][u-ca=iso8601]', [1_767_225_600, 0]],
    ] as const) {
        expect(timestamp(text), text).toEqual(moment);
    }
    for (const text of [
        '-009999-01-02T01:59:58Z',
        '-009999-01-01T00:00:00-25:59:58.4',
        '9999-12-30T22:00:01Z',
        '-000000-01-01T00:00:00Z',
        '+010000-01-01T00:00:00Z',
        '-010000-12-31T23:59:59-25:59:59',
        '2026-01-01T00:00:00',
        '2026-01-01T00:00:00Z[!u-ca=iso8601]',
    ]) {
        expect(timestamp(text), text).toBeUndefined();
    }
});

test('annotations are read as RFC 9557 writes them, however many there are', () => {
    const moment = '2026-01-01T00:00:00Z';
    for (const annotations of [
        '[!Europe/Amsterdam]',
        '[a=b-c-d][_x-1=Y]',
        `[a${'/a'.repeat(20_000)}]${'[u-ca=x-y]'.repeat(20_000)}`,
        `[a=b${'-c'.repeat(20_000)}]`,
    ]) {
        expect(timestamp(moment + annotations), annotations).toEqual([1_767_225_600, 0]);
    }
    for (const annotations of [
        '[Europe/]',
        '[Europe//Amsterdam]',
        '[Europe/Amsterdam',
        '[a=b-]',
        '[a=]',
        '[=b]',
        '[A=b]',
        '[Etc/GMT+1][a=b',
        '[a/b][c=d]x',
        '[a][!b=c]',
    ]) {
        expect(timestamp(moment + annotations), annotations).toBeUndefined();
    }
});

test('long annotations are read a run at a time, without running out of stack', () => {
    const moment = '2026-01-01T00:00:00Z';
    const zone = `[${'a/'.repeat(3_000_000)}b]`;
    const values = `[k=${'a-'.repeat(3_000_000)}b]`;
    expect(timestamp(`${moment}${zone}`)).toEqual([1_767_225_600, 0]);
    expect(timestamp(`${moment}${values}`)).toEqual([1_767_225_600, 0]);
    expect(timestamp(`${moment}[Europe/Amsterdam]${values}`)).toEqual([1_767_225_600, 0]);
    for (const rest of ['[a/]', '[a', '[k=]', '[k=a-]', '[k=a', '[k', '[1=a]', '[!a=b]', 'x']) {
        expect(timestamp(`${moment}[UTC]${rest}`), rest).toBeUndefined();
    }
    expect(timestamp(`${moment}[a/`)).toBeUndefined();
    expect(timestamp(`${moment}[k=b]`)).toEqual([1_767_225_600, 0]);
});
