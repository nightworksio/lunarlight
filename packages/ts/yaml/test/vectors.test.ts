import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases, expected } from './cases.ts';
import { float } from './float.ts';

test('every vector of read/, stream/, suite/, where/, node/ and edit/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(400);
    expect(all.some(({ path }) => path.startsWith('node/'))).toBe(true);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess', text: '' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'edit', how: 'guess', text: '' })).toThrow(
        'edit/guess is no kind of edit this runner knows',
    );
    expect(() => answer({ kind: 'read', text: 1 })).toThrow('is no text');
    expect(() => answer({ kind: 'read', text: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read', text: '{$a: 1}' })).toThrow('starts with `$`');
});

test('a float is written so that it is never taken for an integer', () => {
    expect(float(1000)).toEqual({ $float: '1000' });
    expect(float(-0)).toEqual({ $float: '-0' });
    expect(float(Number.NaN)).toEqual({ $float: 'nan' });
    expect(float(Infinity)).toEqual({ $float: 'inf' });
    expect(float(-Infinity)).toEqual({ $float: '-inf' });
    expect(
        expected({ ok: [{ $float: '1e3' }, { a: { $float: 'nan' } }, { $float: '-0.0' }] }),
    ).toEqual({
        ok: [{ $float: '1000' }, { a: { $float: 'nan' } }, { $float: '-0' }],
    });
    expect(() => expected({ $float: 1 })).toThrow('a float is written as text');
});
