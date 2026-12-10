import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of algorithm/, key/, ecdsa/, jwk-set/, jws/, claims/, vapid/key/, vapid/subject/, parts/, digest/, bucket/ and rollout/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(235);
    for (const part of [
        'algorithm/',
        'key/private/',
        'key/takes/',
        'ecdsa/to-der/',
        'jwk-set/',
        'jws/',
        'claims/',
        'vapid/key/',
        'vapid/subject/',
        'parts/',
        'digest/',
        'bucket/',
        'rollout/',
    ]) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});
