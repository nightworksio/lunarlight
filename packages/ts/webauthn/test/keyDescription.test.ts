// An Android key's description read by itself: the origin Android numbers, the lower of its levels,
// and nothing read of a chain of no certificate. The vectors answer the rest.
import { x509 } from '@nightworksio/lunarlight-crypto';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';
import { expect, test } from 'vitest';

import { KEY_ORIGINS, unverifiedKeyDescription } from '../src/index.ts';
import { originOf } from '../src/keyDescription.ts';
import { input } from './make.ts';
import { thrown } from './thrown.ts';

/** What the chain of the vector at `path` says of its key. */
function described(path: string) {
    const chain = input(`android-attest/description/${path}`)['chain'] as unknown[];
    return unverifiedKeyDescription(
        chain.map((der) => x509.Certificate.read(fromBase64url(String(der)) ?? new Uint8Array())),
    );
}

test('an origin is the one Android numbers, in one byte', () => {
    expect(KEY_ORIGINS.map((_, number) => originOf(Uint8Array.of(number)))).toEqual(KEY_ORIGINS);
    expect(originOf(undefined)).toBeUndefined();
    for (const none of [[], [5], [0xff], [0, 0]]) {
        expect(
            thrown(() => originOf(Uint8Array.from(none))),
            String(none),
        ).toBe('key_description');
    }
});

test('a description is believed as far as the lower of its levels', () => {
    const apart = described('attested-in-the-trusted-environment-kept-in-strong-box');
    expect([apart.attestationLevel, apart.keyLevel, apart.securityLevel]).toEqual([
        'trusted_environment',
        'strong_box',
        'trusted_environment',
    ]);
    expect(described('attested-in-software').securityLevel).toBe('software');
});

test('a chain of no certificate describes no key', () => {
    expect(thrown(() => unverifiedKeyDescription([]))).toBe('key_description');
});
