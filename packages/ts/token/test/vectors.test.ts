import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of mint/, read/, once/, hash/, random/ and code/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(157);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', async () => {
    await expect(answer({ kind: 'guess' })).rejects.toThrow('no kind of case guess');
    await expect(answer({ kind: 'random', drawn: 1 })).rejects.toThrow('is no text');
    await expect(answer({ kind: 'random', drawn: '', more: 1 })).rejects.toThrow(
        'does not know how to answer more',
    );
});
