import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Retirement, RetirementError } from '../src/index.ts';

const SINCE = '2026-06-30T00:00:00Z';
const SUNSET = '2027-06-30T00:00:00Z';

/** What `make` is refused for. */
function refused(make: () => Retirement): RetirementError {
    try {
        make();
    } catch (error) {
        return error as RetirementError;
    }
    throw new Error('it was not refused');
}

test('a retirement says only what is decided, and changes none before it', () => {
    const bare = Retirement.read(SINCE);
    const whole = Retirement.read(SINCE, SUNSET)
        .followedBy('https://api.example/v2')
        .explainedAt('/docs#v2');
    expect(whole.write()).toEqual([
        ['deprecation', '@1782777600'],
        ['sunset', 'Wed, 30 Jun 2027 00:00:00 GMT'],
        [
            'link',
            '<https://api.example/v2>; rel="successor-version", </docs#v2>; rel="deprecation"',
        ],
    ]);
    expect(bare.explainedAt('/docs').write()).toEqual([
        ['deprecation', '@1782777600'],
        ['link', '</docs>; rel="deprecation"'],
    ]);
    expect(bare.write()).toEqual([['deprecation', '@1782777600']]);
});

test('a moment is a timestamp from 1970 on, kept to its second', () => {
    const since = (text: string) => Retirement.read(text).write()[0]?.[1];
    expect(since('1970-01-01T00:00:00Z')).toBe('@0');
    expect(since('1970-01-01T00:00:01.999Z')).toBe('@1');
    for (const text of ['1969-12-31T23:59:59.999Z', '2026-06-30', 'soon']) {
        expect(refused(() => Retirement.read(text)).kind, text).toBe('moment');
        expect(refused(() => Retirement.read(SINCE, text)).kind, text).toBe('moment');
    }
});

test('a route goes no earlier than it is deprecated', () => {
    expect(refused(() => Retirement.read(SUNSET, SINCE)).kind).toBe('order');
    expect(Retirement.read(SINCE, SINCE).write()[1]?.[0]).toBe('sunset');
});

test('a target that would end its link is refused', () => {
    const route = Retirement.read(SINCE);
    for (const target of [
        '',
        '/a b',
        '/a>; rel=x',
        '/a<',
        '/a"',
        '/a\r\nx: y',
        '/é',
        '<a',
        'a\n',
    ]) {
        expect(refused(() => route.followedBy(target)).kind, target).toBe('target');
        expect(refused(() => route.explainedAt(target)).kind, target).toBe('target');
    }
});

test('each refusal says its kind in the crate’s words, and the kinds are the crate’s', () => {
    const said = {
        moment: 'a moment of a retirement is no RFC 3339 timestamp from 1970 on',
        order: 'the route goes before it is deprecated',
        target: "a link's target is empty or holds a character no target does",
    } as const;
    expect(Object.keys(said)).toEqual(tables('http')['RETIREMENT_KINDS']);
    expect(refused(() => Retirement.read('soon')).message).toBe(said.moment);
    expect(refused(() => Retirement.read(SUNSET, SINCE)).message).toBe(said.order);
    const target = refused(() => Retirement.read(SINCE).followedBy(''));
    expect([target.message, target.name]).toEqual([said.target, 'RetirementError']);
});
