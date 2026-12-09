import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

test('every vector of cron/, fires/ and quiet/ is answered', async () => {
    const all = vectorsOf('schedule');
    for (const part of ['cron/', 'fires/', 'quiet/']) {
        expect(all.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ text: '@daily', more: 1 })).toThrow('does not know how to answer more');
    expect(() =>
        answer({ window: '22:00-07:00', zone: 'UTC', at: ['9999-12-30T08:00:00Z'] }),
    ).toThrow('has no stretch');
});
