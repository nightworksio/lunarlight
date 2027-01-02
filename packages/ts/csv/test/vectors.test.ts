import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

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
    for (const neither of [{ kind: 'read' }, { kind: 'read', text: 'a', hex: '61' }]) {
        expect(() => answer(neither)).toThrow('the vector holds its file as text or as hex');
    }
});
