import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of algorithm/, der/, der-tag/, der-write/, pem/, cose-key/, key/, ecdsa/, jwk-set/, jws/, claims/, jwt/, x509/read/, vapid/key/, vapid/subject/, parts/, digest/, hash/, bucket/, rollout/, base64/, hex/, jwk-write/ and password/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(816);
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
        'base64/encode/',
        'base64/decode/',
        'hex/encode/',
        'hex/decode/',
        'jwk-write/',
        'password/make/',
        'password/check/',
    ]) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});
