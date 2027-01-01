// What a chain that breaks a rule vouches for: one past its end that a factory put into a phone, one
// that reaches no root a relying party has, and one that reaches a root of a model it takes.
import { CryptoError, type Verify, type x509 } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import { key, verify } from '../../crypto/test/certificates.ts';
import { rooted, type Trust } from '../src/attestation.ts';
import {
    Ceremony,
    RegistrationResponse,
    RelyingParty,
    StatusList,
    type WebAuthnError,
} from '../src/index.ts';
import { COMMON, type Name, SERIAL, made } from './chains.ts';
import { input } from './make.ts';

const NOW = new Date('2040-06-01T00:00:00Z');
/** The name of the root a factory's certificates hold under. */
const FACTORY: Name = [SERIAL, 'f92009e853b6b045'];
const PHONE: Name = [COMMON, 'Android Keystore Key'];
const MAKER: Name = [COMMON, 'Maker'];
const BATCH: Name = [SERIAL, '0c0a'];

const ROOT = made({ subject: FACTORY, key: key(1), issuer: FACTORY, by: key(1), until: 2049 });
/** Another root of the factory's name, of another key. */
const OTHER = made({ subject: FACTORY, key: key(2), issuer: FACTORY, by: key(2), until: 2049 });
/** The root as it was issued first, which is past its end. */
const EARLIER = made({ subject: FACTORY, key: key(1), issuer: FACTORY, by: key(1), until: 2035 });

/** The certificate of the key itself, signed by `by` and holding up to the start of `until`. */
const leaf = (issuer: Name, by: number, until: number): x509.Certificate =>
    made({ subject: PHONE, key: key(9), issuer, by: key(by), until, authority: false });

/** The authority `subject` with the key `own`, which the root signed. */
const authority = (subject: Name, own: number, until: number): x509.Certificate =>
    made({ subject, key: key(own), issuer: FACTORY, by: key(1), until });

const trust = (changes: Partial<Trust> = {}): Trust => ({
    roots: [ROOT, OTHER],
    unrooted: 'refused',
    keystore: 'hardware',
    statusList: StatusList.read('{"entries":{}}'),
    models: undefined,
    now: NOW,
    ...changes,
});

/** What `chain` vouches for, or the rule it broke. */
async function vouched(
    chain: readonly x509.Certificate[],
    changes: Partial<Trust> = {},
    dated = false,
    asked: Verify = verify,
): Promise<string> {
    try {
        return await rooted(asked, trust(changes), chain, dated);
    } catch (error) {
        const refused = error as WebAuthnError;
        return refused.chain?.kind ?? refused.kind;
    }
}

test('the root’s own certificate is left off a chain, whichever of the roots it is', async () => {
    // What is below it holds, so the chain does, though the root was issued anew since.
    const held = [leaf(BATCH, 5, 2049), authority(BATCH, 5, 2049)];
    expect(await vouched([...held, EARLIER])).toBe('certified');
    expect(await vouched([...held, EARLIER], { roots: [OTHER, ROOT] })).toBe('certified');
    // And the serial number it names is not that of the certificate under it.
    const unnamed = [leaf(MAKER, 5, 2035), authority(MAKER, 5, 2035)];
    expect(await vouched([...unnamed, EARLIER])).toBe('out_of_date');
});

test('an authority of the root’s name with a key of its own is held to the root as any other', async () => {
    const named = made({ subject: FACTORY, key: key(7), issuer: FACTORY, by: key(1), until: 2035 });
    expect(await vouched([leaf(FACTORY, 7, 2035), named])).toBe('certified_expired');
});

test('a factory names the serial number of the certificate under the root', async () => {
    // Between the key's and that one is one of the maker's, which names none.
    const batch = authority(BATCH, 5, 2035);
    const maker = made({ subject: MAKER, key: key(6), issuer: BATCH, by: key(5), until: 2035 });
    expect(await vouched([leaf(MAKER, 6, 2035), maker, batch])).toBe('certified_expired');
    // The other way round it is the maker's that is under the root.
    const top = authority(MAKER, 6, 2035);
    const below = made({ subject: BATCH, key: key(5), issuer: MAKER, by: key(6), until: 2035 });
    expect(await vouched([leaf(BATCH, 5, 2035), below, top])).toBe('out_of_date');
});

test('only a chain that is past its end, of a phone, is asked whether a factory made it', async () => {
    const chain = [leaf(BATCH, 5, 2035), authority(BATCH, 5, 2035)];
    expect(await vouched(chain)).toBe('certified_expired');
    // Of another format each certificate is held to its dates.
    expect(await vouched(chain, {}, true)).toBe('out_of_date');
    // One that breaks another rule is refused for it, though what is below it is a factory's.
    const barred = made({
        subject: FACTORY,
        key: key(1),
        issuer: FACTORY,
        by: key(1),
        until: 2049,
        authority: false,
    });
    const held = [leaf(BATCH, 5, 2049), authority(BATCH, 5, 2049)];
    expect(await vouched(held)).toBe('certified');
    expect(await vouched([...held, barred])).toBe('not_an_authority');
});

test('a chain to no root is taken where the relying party says so, and no other that is refused', async () => {
    const held = [leaf(BATCH, 5, 2049), authority(BATCH, 5, 2049)];
    const unchecked: Verify = () =>
        Promise.reject(new CryptoError('unsupported', undefined, 'Ed25519'));
    for (const [chain, asked, refused, allowed] of [
        // Another signed it, so it reaches no root.
        [[leaf(MAKER, 7, 2049)], verify, 'no_root', 'uncertified'],
        // Nobody knows whether a root signed it.
        [[leaf(FACTORY, 1, 2049)], unchecked, 'unsupported_algorithm', 'uncertified'],
        // Its certificates do not follow on each other.
        [held.toReversed(), verify, 'unlinked', 'unlinked'],
    ] as const) {
        expect(await vouched(chain, {}, true, asked)).toBe(refused);
        expect(await vouched(chain, { unrooted: 'allowed' }, true, asked)).toBe(allowed);
    }
});

test('a model is vouched for by a factory’s chain past its end as by one that holds', async () => {
    const given = input('registration/attested/android-key-factory-expired');
    const { roots, ...configuration } = JSON.parse(String(given['configuration'])) as {
        roots: Record<string, string[]>;
    };
    const party = RelyingParty.fromJson(
        JSON.stringify({
            ...configuration,
            formats: ['android-key'],
            models: {
                models: [
                    {
                        aaguid: 'ade9705e-1ce7-085b-899a-540d02199bf8',
                        roots: [0],
                        keys: [],
                        attachments: [],
                        description: null,
                        reports: [],
                    },
                ],
                roots: roots['android-key'],
                next_update: '2099-01-01',
                number: 1,
                overdue: 'refused',
                judging: 'history',
                refused: ['REVOKED'],
            },
        }),
    );
    const registered = await party.register(
        Ceremony.fromJson(String(given['ceremony'])),
        RegistrationResponse.fromJson(String(given['response'])),
        new Date(Number(given['now']) * 1000),
    );
    expect(registered.record.attestation).toBe('certified_expired');
});
