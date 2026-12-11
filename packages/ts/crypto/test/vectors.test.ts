import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of algorithm/, der/, der-tag/, der-write/, pem/, cose-key/, key/, ecdsa/, jwk-set/, jws/, claims/, jwt/, x509/read/, vapid/key/, vapid/subject/, parts/, digest/, hash/, bucket/ and rollout/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(235);
    for (const part of [
        'algorithm/cose/',
        'der/',
        'der-write/',
        'der-tag/',
        'pem/armour/',
        'pem/unarmour/',
        'pem/private/',
        'cose-key/',
        'key/private/',
        'key/takes/',
        'ecdsa/to-der/',
        'jwk-set/',
        'jws/',
        'claims/',
        'jwt/',
        'x509/read/',
        'vapid/key/',
        'vapid/subject/',
        'parts/',
        'digest/',
        'hash/',
        'bucket/',
        'rollout/',
    ]) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});
