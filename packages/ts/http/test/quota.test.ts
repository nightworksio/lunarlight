import { expect, test } from 'vitest';

import { quotaPolicies, quotaStandings } from '../src/index.ts';

test('a window is written in whole seconds rounded up, and a policy’s is one at least', () => {
    const policy = (window: number) => quotaPolicies([{ name: 'a', quota: 5, window }]);
    expect([0, 1000, 1001].map(policy)).toEqual(['"a";q=5;w=1', '"a";q=5;w=1', '"a";q=5;w=2']);
    const left = (window: number) => quotaStandings([{ name: 'a', left: 0, window }]);
    expect([0, 1000, 1001].map(left)).toEqual(['"a";a=0;w=0', '"a";a=0;w=1', '"a";a=0;w=2']);
    expect(quotaPolicies([{ name: 'a', quota: 5 }])).toBe('"a";q=5');
    expect(quotaStandings([{ name: 'a', left: 5 }])).toBe('"a";a=5');
});

test('each limit is named once, whatever its case', () => {
    expect(
        quotaPolicies([
            { name: 'Daily', quota: 1000 },
            { name: 'burst', quota: 10 },
            { name: 'daily', quota: 5 },
        ]),
    ).toBe('"Daily";q=1000, "burst";q=10');
});

test('a name is quoted, and what no field holds is not written', () => {
    expect(quotaPolicies([{ name: String.raw`a";q=9\"`, quota: 1 }])).toBe(
        String.raw`"a\";q=9\\\"";q=1`,
    );
    expect(quotaPolicies([])).toBeUndefined();
    expect(quotaStandings([])).toBeUndefined();
    for (const name of ['café', 'a\r\nb', 'a\u007f']) {
        expect(quotaPolicies([{ name, quota: 1 }]), name).toBeUndefined();
    }
    expect(quotaPolicies([{ name: ' ~', quota: 1 }])).toBe('" ~";q=1');
    const count = (left: number) => quotaStandings([{ name: 'a', left }]);
    expect(count(999_999_999_999_999)).toBe('"a";a=999999999999999');
    for (const left of [1_000_000_000_000_000, -1, 0.5]) {
        expect(count(left)).toBeUndefined();
    }
    expect(quotaStandings([{ name: 'a', left: 1, window: 1e18 }])).toBeUndefined();
});
