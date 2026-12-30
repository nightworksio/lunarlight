import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of every kind is answered', async () => {
    const all = cases();
    for (const kind of ['html/escape/', 'html/text/', 'html/tree/']) {
        expect(all.some(({ path }) => path.startsWith(kind))).toBe(true);
    }
    expect(all.length).toBeGreaterThanOrEqual(28);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'html/tree', text: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'html/text', text: '', controls: 'shown' })).toThrow(
        'shown is no way of writing a control character',
    );
    expect(() => answer({ kind: 'html/escape', text: '', quotes: 'yes' })).toThrow(
        '"yes" is no boolean',
    );
});
