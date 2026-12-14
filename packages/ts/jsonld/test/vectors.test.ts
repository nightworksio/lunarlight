import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of every kind is answered', async () => {
    const all = cases();
    for (const part of ['read/', 'is/', 'duration/read/', 'duration/write/', 'script/']) {
        expect(all.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(all.length).toBeGreaterThanOrEqual(117);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', html: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read', html: '', options: { width: 1 } })).toThrow(
        'does not know how to answer width',
    );
    expect(() => answer({ kind: 'script', json: '[]', limits: { bytes: 1 } })).toThrow(
        'is no number',
    );
});
