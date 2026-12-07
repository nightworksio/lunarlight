import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of algorithm/, key/, ecdsa/ and the Ed25519 cases of verify/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(125);
    for (const part of [
        'algorithm/',
        'key/private/',
        'key/takes/',
        'ecdsa/to-der/',
        'verify/ed25519/',
    ]) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});
