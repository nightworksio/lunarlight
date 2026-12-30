import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of json/, english/, open/ and fields/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(20);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'english', arguments: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    const alone = (kind: string, value: unknown) => ({
        kind: 'english',
        arguments: [{ kind, value }],
    });
    expect(() => answer(alone('said', {}))).toThrow('no kind of argument written alone said');
    const within = (kind: string, value: unknown) => ({
        kind: 'json',
        said: { id: 'a', arguments: [{ name: 'n', marking: 'public', kind, value }] },
    });
    expect(() => answer(within('guess', ''))).toThrow('no kind of argument guess');
    expect(() => answer(within('decimal', 'x'))).toThrow('the text writes no such argument');
});
