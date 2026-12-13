import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { Cron } from '../src/index.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of cron/, fires/, quiet/, weekly/ and instant/ is answered', async () => {
    const all = cases();
    for (const part of ['cron/', 'fires/', 'quiet/', 'weekly/', 'instant/']) {
        expect(all.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'next', text: '@daily' })).toThrow(
        'next/ is no kind of case this runner knows',
    );
    expect(() => answer({ text: '@daily' })).toThrow('undefined/ is no kind of case');
    expect(() => answer({ kind: 'cron', text: '@daily', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() =>
        answer({ kind: 'quiet', window: '22:00-07:00', zone: 'UTC', at: ['9999-12-30T08:00:00Z'] }),
    ).toThrow('has no stretch');
    expect(() =>
        answer({ kind: 'instant', zone: 'UTC', wall: '2026-01-01 00:00', gap: 'jump' }),
    ).toThrow('is no wall clock');
    expect(() =>
        answer({ kind: 'instant', zone: 'UTC', wall: '2026-01-01T00:00:00', gap: 'leap' }),
    ).toThrow('leap is no gap');
});

test('a refusal names the field it is about, and only where it is about one', () => {
    expect(places(new Error('other'))).toEqual({});
    expect(places(failed(() => Cron.parse('@reboot')))).toEqual({});
    expect(places(failed(() => Cron.parse('* 24 * * *')))).toEqual({ field: 'hour' });
});

/** What `run` throws. */
function failed(run: () => unknown): unknown {
    try {
        run();
    } catch (error) {
        return error;
    }
    throw new Error('it was not refused');
}
