import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer, places, unalike } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of keyed/ and text/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(117);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'keyed', base: {}, ours: {}, theirs: {}, more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'keyed', base: {}, ours: {}, theirs: {}, judge: 'whim' })).toThrow(
        'no judge whim',
    );
    expect(() =>
        answer({ kind: 'text', base: '', ours: '', theirs: '', limits: { lines: '1' } }),
    ).toThrow('"1" is no number');
});

test('a keyed vector holds no number that a language reads otherwise than as written', () => {
    const kept = cases()
        .filter(({ path }) => path.startsWith('keyed/'))
        .flatMap(({ path }) =>
            unalike(source(`vectors/merge/${path}`)).map((n) => `${path}: ${n}`),
        );
    expect(kept).toEqual([]);
});

test('a float and an integer past 2^53 - 1 are told, and the integers below are not', () => {
    expect(unalike('{"k": [9007199254740991, -9007199254740991, 0, "1.0", true, null]}')).toEqual(
        [],
    );
    expect(unalike('{"k": 1.0, "j": [2.5, 1e3]}')).toEqual(['1.0', '2.5', '1e3']);
    expect(unalike('[9007199254740992, {"k": -9007199254740992}]')).toEqual([
        '9007199254740992',
        '-9007199254740992',
    ]);
});
