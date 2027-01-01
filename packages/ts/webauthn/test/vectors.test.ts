import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of every kind is answered', async () => {
    const all = cases();
    for (const part of [
        'configuration/',
        'registration-options/',
        'authentication-options/',
        'registration/',
        'authentication/',
        'record/',
        'ceremony/',
        'models/',
        'metadata/',
        'app-attest/configuration/',
        'app-attest/attestation/',
        'app-attest/assertion/',
        'app-attest/key/',
        'android-attest/configuration/',
        'android-attest/attestation/',
        'android-attest/description/',
    ]) {
        expect(
            all.some((vector) => vector.path.startsWith(part)),
            part,
        ).toBe(true);
    }
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', async () => {
    await expect(answer({ kind: 'guess' })).rejects.toThrow('no kind of case guess');
    await expect(answer({ kind: 'record', record: '{}', more: 1 })).rejects.toThrow(
        'does not know how to answer more',
    );
});
