import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { vectors } from './files.ts';

test('every vector is answered', async () => {
    const all = vectors();
    expect(all.length).toBeGreaterThan(50);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('a vector that asks what no runner knows is refused', async () => {
    await expect(answer({ guess: [] })).rejects.toThrow('does not know how to answer guess');
});

test('a file that is written otherwise than it was read is no answer', async () => {
    const file = '{"version":1,"exchanges":[]}';
    await expect(answer({ file })).rejects.toThrow('is written otherwise');
});
