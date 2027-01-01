import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of a file, its string writer and a refusal’s place is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(590);
    const kinds = ['keys', 'len', 'span', 'quoted', 'bare', 'spelt', 'spelling', 'where/set'];
    for (const kind of kinds) {
        expect(all.some(({ input }) => input['kind'] === kind)).toBe(true);
    }
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', text: 1 })).toThrow('is no text');
    expect(() => answer({ kind: 'read', text: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'quoted', text: '', path: [] })).toThrow(
        'does not know how to answer path',
    );
    expect(() => answer({ kind: 'where/get', text: 'a = 1\n', path: ['a'] })).toThrow(
        'where/get asks for a refusal, and was answered',
    );
});
