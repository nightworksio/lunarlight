import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { ED25519, answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every Ed25519 case of verify/ and every case of the agreement, the push messages and the coding is answered', async () => {
    const vectors = cases();
    for (const part of [
        ...ED25519,
        'agree/',
        'agreement-public/',
        'push-seal/',
        'push-open/',
        'coded-seal/',
        'coded-open/',
    ]) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});

test('a case of a kind this package does not answer is refused', async () => {
    for (const path of ['sign/hs256', 'verify/es256', 'seal/a-value']) {
        await expect(answer({ case: path })).rejects.toThrow(RangeError);
    }
});
