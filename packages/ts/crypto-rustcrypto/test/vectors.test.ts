import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every Ed25519 case of verify/ and every case of the agreement, the push messages and the coding is answered', async () => {
    const vectors = cases();
    for (const part of [
        'verify/ed25519/',
        'verify/eddsa',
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
