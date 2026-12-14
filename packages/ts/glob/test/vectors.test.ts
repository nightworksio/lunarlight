import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of match/, characters/, overlap/, below/, captures/, fill/ and word/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(170);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'match', glob: '*', paths: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'match', glob: '*', paths: [], deep: 'yes' })).toThrow(
        '"yes" is no yes or no',
    );
    expect(() => answer({ kind: 'overlap', globs: ['*'] })).toThrow('an overlap is of two globs');
    expect(() =>
        answer({
            kind: 'captures',
            glob: '{s}',
            slots: true,
            paths: ['a'],
            accepts: { s: { more: 1 } },
        }),
    ).toThrow('does not know how to answer more');
});
