import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of endpoint/, topic/, subscription/, request/ and answer/ is answered', async () => {
    const all = cases();
    for (const part of ['endpoint/', 'topic/', 'subscription/', 'request/', 'answer/']) {
        expect(
            all.some((vector) => vector.path.startsWith(part)),
            part,
        ).toBe(true);
    }
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', async () => {
    await expect(answer({ kind: 'guess' })).rejects.toThrow('no kind of case guess');
    await expect(answer({ kind: 'topic', topic: 'a', more: 1 })).rejects.toThrow(
        'does not know how to answer more',
    );
});
