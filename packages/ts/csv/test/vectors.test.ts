import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

const places = (error: unknown): Readonly<Record<string, unknown>> => {
    const { line, at } = error as { readonly line?: number; readonly at?: number };
    return { ...(line === undefined ? {} : { line }), ...(at === undefined ? {} : { at }) };
};

test('every vector of read/, write/ and guard/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(79);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'guard', cell: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read', text: 'a', limits: { rows: '1' } })).toThrow(
        '"1" is no number',
    );
});
