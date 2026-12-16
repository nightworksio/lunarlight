import { expect, test } from 'vitest';

import { quick } from '../../tools/quick.ts';
import { type Vector, failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

const every = cases();

/**
 * Whether `vector` hashes a password at a cost past what a run for the mutants answers: Argon2id
 * over more than 4 MiB a pass, bcrypt past cost 6 or PBKDF2 past 1,000 iterations. Every mutant runs
 * the tests instrumented, where a hash at OWASP's parameters, bcrypt's cost of 10 or Qt's 100,000
 * iterations takes minutes, past a test's time. The plain run answers them, and the mutants' run
 * answers every step of each at the costs of the others. A refusal, made before anything is hashed,
 * is answered in both.
 */
function costly({ input, expect: expected }: Vector): boolean {
    const ok = typeof expected === 'object' && expected !== null && 'ok' in expected;
    const answered = ok ? (expected.ok as { hashing?: unknown } | null) : null;
    const hashing = (input['hashing'] ?? answered?.hashing) as Record<string, number> | undefined;
    if (!ok || hashing === undefined) {
        return false;
    }
    const work = [
        (hashing['memory'] ?? 0) * (hashing['passes'] ?? 0) > 4096,
        (hashing['cost'] ?? 0) > 6,
        (hashing['iterations'] ?? 0) > 1000,
    ];
    return quick(false, work.includes(true));
}

/** The directories of vectors/crypto/ the package answers, each the vectors of a test of its own. */
const DIRECTORIES = [...new Set(every.map(({ path }) => path.slice(0, path.indexOf('/'))))];

test('the vectors of algorithm/, der/, der-tag/, der-write/, pem/, cose-key/, key/, ecdsa/, jwk-set/, jws/, claims/, jwt/, x509/read/, vapid/key/, vapid/subject/, parts/, digest/, hash/, bucket/, rollout/, base64/, base64url/, hex/, jwk-write/, password/ and coded-read/ are answered', () => {
    expect(every.length).toBeGreaterThanOrEqual(832);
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
        'key/raw/',
        'key/read/',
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
        'base64/decode-into/',
        'base64url/decode-into/',
        'hex/encode/',
        'hex/decode/',
        'hex/lower/',
        'jwk-write/',
        'password/make/',
        'password/check/',
        'coded-read/',
    ]) {
        expect(every.some(({ path }) => path.startsWith(part))).toBe(true);
    }
});

test.each(DIRECTORIES)('every vector of %s/ is answered', async (directory) => {
    const vectors = every.filter(
        (vector) => vector.path.startsWith(`${directory}/`) && !costly(vector),
    );
    expect(vectors.length).toBeGreaterThan(0);
    expect(await failures(vectors, answer)).toEqual([]);
});
