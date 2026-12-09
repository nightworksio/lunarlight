import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { Cron } from '../src/index.ts';
import { answer, kinded, places } from './answer.ts';

test('every vector of cron/, fires/ and quiet/ is answered', async () => {
    const all = kinded(vectorsOf('schedule'));
    for (const part of ['cron/', 'fires/', 'quiet/']) {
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
