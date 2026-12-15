import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';
import { FAMILIES, allCases, familyCases } from './families.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(160);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('every vector is answered by one package, or waits on a family that is not done', () => {
    const answered = [cases(), ...FAMILIES.map(familyCases)].flat().map(({ path }) => path);
    expect(new Set(answered).size).toBe(answered.length);
    const waiting = allCases().filter(({ path }) => !answered.includes(path));
    for (const { path } of waiting) {
        const of = FAMILIES.filter(({ words }) => words.some((word) => path.includes(word)));
        expect(of.length, path).toBeGreaterThan(0);
        expect(of[0]?.done, path).toBe(false);
    }
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'request', more: 1 })).toThrow('does not know how to answer more');
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'repository', forge: 'gitea' })).toThrow('no such forge');
    expect(() => answer({ kind: 'request', forge: 'github', call: { issue: 1, pull: 2 } })).toThrow(
        'one known key',
    );
    expect(() =>
        answer({ kind: 'request', forge: 'github', call: { issues: { which: 'some' } } }),
    ).toThrow('no such which');
    expect(() =>
        answer({ kind: 'request', forge: 'github', call: { issues: { since: 'now' } } }),
    ).toThrow('no moment');
    expect(() => answer({ kind: 'request', forge: 'github', page: '1', call: {} })).toThrow(
        '"1" is no number',
    );
});
