// An RFC 3339 timestamp, read to the nanosecond as the Rust crate reads one.
import { expect, test } from 'vitest';

import { LATEST_INSTANT } from '@nightworksio/lunarlight-shared';

import { EARLIEST_TIMESTAMP, timestamp } from '../src/index.ts';

/** 2026-01-01T00:00:00Z, in nanoseconds since 1970. */
const NEW_YEAR = 1_767_225_600_000_000_000n;

test('a timestamp is read to the nanosecond as the Rust crate reads one', () => {
    for (const [text, moment] of [
        ['1970-01-01T00:00:00Z', 0n],
        ['1969-12-31T23:59:59.25Z', -750_000_000n],
        ['2026-01-01T00:00:00,123456789+01', 1_767_222_000_123_456_789n],
        ['2026-01-01T00:00:60Z', 1_767_225_659_000_000_000n],
        ['-009999-01-02T01:59:59Z', BigInt(EARLIEST_TIMESTAMP) * 1_000_000_000n],
        ['-009999-01-01T00:00:00-25:59:59', BigInt(EARLIEST_TIMESTAMP) * 1_000_000_000n],
        ['9999-12-30T22:00:00.999999999Z', LATEST_INSTANT],
        ['2026-01-01T00:00:00Z[Europe/Amsterdam][u-ca=iso8601]', NEW_YEAR],
    ] as const) {
        expect(timestamp(text), text).toBe(moment);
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
        expect(timestamp(moment + annotations), annotations).toBe(NEW_YEAR);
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
    expect(timestamp(`${moment}${zone}`)).toBe(NEW_YEAR);
    expect(timestamp(`${moment}${values}`)).toBe(NEW_YEAR);
    expect(timestamp(`${moment}[Europe/Amsterdam]${values}`)).toBe(NEW_YEAR);
    for (const rest of ['[a/]', '[a', '[k=]', '[k=a-]', '[k=a', '[k', '[1=a]', '[!a=b]', 'x']) {
        expect(timestamp(`${moment}[UTC]${rest}`), rest).toBeUndefined();
    }
    expect(timestamp(`${moment}[a/`)).toBeUndefined();
    expect(timestamp(`${moment}[k=b]`)).toBe(NEW_YEAR);
});

test('a month, a day and an offset are held to what they can be', () => {
    for (const text of [
        '2024-00-01T00:00:00Z',
        '2024-13-01T00:00:00Z',
        '2024-01-00T00:00:00Z',
        '2024-01-01T00:00:00+26:00',
        '2024-01-01T00:00:00+00:00:60',
        '2024-01-01T00:00:00+25:59:59.5',
    ]) {
        expect(timestamp(text), text).toBeUndefined();
    }
    expect(timestamp('2024-01-01T00:00:00+25:59:59.4')).toBe(
        BigInt(Date.UTC(2023, 11, 30, 22, 0, 1) / 1000) * 1_000_000_000n,
    );
    expect(timestamp('2024-01-01T00:00:00z')).toBe(
        BigInt(Date.UTC(2024, 0, 1) / 1000) * 1_000_000_000n,
    );
});

test('an annotation opens with its bracket, and a key is followed by its `=`', () => {
    const at = BigInt(Date.UTC(2024, 0, 1) / 1000) * 1_000_000_000n;
    expect(timestamp('2024-01-01T00:00:00Z[Europe/Paris][u-ca=iso8601]')).toBe(at);
    expect(timestamp('2024-01-01T00:00:00Z[+01:00][u-ca=iso8601]')).toBe(at);
    expect(timestamp('2024-01-01T00:00:00Z[!+0100]')).toBe(at);
    expect(timestamp('2024-01-01T00:00:00Z[Europe/Paris]xu=a]')).toBeUndefined();
    expect(timestamp('2024-01-01T00:00:00Z[ab]c]')).toBeUndefined();
    expect(timestamp('2024-01-01T00:00:00Z[UTC][a:b]')).toBeUndefined();
    expect(timestamp('2024-01-01T00:00:00Z[+26:00]')).toBeUndefined();
});
