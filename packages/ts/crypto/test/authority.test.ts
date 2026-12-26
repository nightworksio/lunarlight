import { type Bytes, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';
import { beforeEach, expect, test } from 'vitest';

import { BIT_STRING, NULL, OCTET_STRING, SEQUENCE, explicit, implicit, write } from '../src/der.ts';
import { digestBy } from '../src/hash.ts';
import { type Algorithm, CryptoError, Jwk, type PublicKey, x509 } from '../src/index.ts';
import { AUTHORITY, certificate, fake, key, oid, verify } from './certificates.ts';
import { SEED, okp } from './keys.ts';

const { Authority, Certificate, Check, MOST_NAMES, MadeError, Named, SelfSigned, X509Error } = x509;

const JWK = Jwk.readSecret(Secret.of(okp({ d: SEED })));

/** What `half` is, which the fixture holds. */
function there<T>(half: T | undefined): T {
    if (half === undefined) {
        throw new TypeError('the fixture is a private key');
    }
    return half;
}

const KEY = there(JWK.private());
const PUBLIC = there(JWK.public());
const CERTIFIED = key(9);

/** The algorithm of each signature asked for since the test began. */
const signed: Algorithm[] = [];
beforeEach(() => {
    signed.length = 0;
});

/** Signs as `verify` holds a signature of the fixture's key. */
function sign(algorithm: Algorithm, _key: unknown, message: Bytes): Promise<Uint8Array> {
    signed.push(algorithm);
    return Promise.resolve(fake(PUBLIC, message).subarray(0, 32));
}

const publicOf = (): Promise<PublicKey> => Promise.resolve(PUBLIC);

/** The extension of the type `typed` that holds `value`. */
function extension(typed: string, value: Bytes): Bytes {
    return write(SEQUENCE, oid(typed), write(OCTET_STRING, value));
}

/** The certificate of the fixture's key, under the name `subject`. */
function issuer(subject: string, ...extensions: readonly Bytes[]): x509.Certificate {
    return Certificate.read(certificate(subject, PUBLIC, subject, PUBLIC, extensions));
}

const ON_EXAMPLE_ORG = extension(
    '2.5.29.30',
    write(SEQUENCE, write(explicit(0), write(SEQUENCE, write(implicit(2), utf8('example.org'))))),
);

function asked(name: string): x509.SelfSigned {
    return SelfSigned.of([Named.dns(name)]).holding(1_735_689_600, 2_000_000_000);
}

/** Why `work` is refused, by its kind, or nothing where it is not. */
async function refused(work: () => unknown): Promise<string | undefined> {
    try {
        await work();
    } catch (error) {
        if (
            error instanceof MadeError ||
            error instanceof X509Error ||
            error instanceof CryptoError
        ) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}

test('a certificate issued is the authority’s, and its chain holds', async () => {
    const ca = issuer('ca', AUTHORITY, ON_EXAMPLE_ORG);
    const authority = Authority.of(ca, KEY);
    const issued = await authority.issue(sign, publicOf, asked('db.example.org'), CERTIFIED);
    expect(issued.key().equals(CERTIFIED)).toBe(true);
    expect(issued.issuer().der()).toEqual(ca.subject().der());
    expect(issued.subject().text('2.5.4.3')).toBe('db.example.org');
    expect([issued.notBefore(), issued.notAfter()]).toEqual([1_735_689_600, 2_000_000_000]);
    expect(issued.basicConstraints()?.authority()).toBe(false);
    expect(issued.extensions().map((held) => held.oid())).toEqual([
        '2.5.29.19',
        '2.5.29.15',
        '2.5.29.37',
        '2.5.29.17',
        '2.5.29.14',
        '2.5.29.35',
    ]);
    expect(signed).toEqual(['Ed25519']);
    await new Check([ca], new Date('2027-01-15T08:00:00Z')).verify(verify, [issued]);
});

test('the authority’s key is named by its own identifier, or by one derived', async () => {
    const derived = (await digestBy('SHA-256', PUBLIC.toSpki().slice(-32))).slice(0, 20);
    const carried = (value: Bytes): Bytes => extension('2.5.29.14', value);
    const serials: Bytes[] = [];
    for (const [extensions, identifier] of [
        [[AUTHORITY], derived],
        [[AUTHORITY, carried(write(OCTET_STRING, utf8('its own')))], utf8('its own')],
        [[AUTHORITY, carried(write(OCTET_STRING))], new Uint8Array()],
        [[AUTHORITY, carried(write(NULL))], derived],
    ] as const) {
        const authority = Authority.of(issuer('ca', ...extensions), KEY);
        const issued = await authority.issue(sign, publicOf, asked('example.org'), CERTIFIED);
        const named = issued.extension('2.5.29.35');
        expect(named?.critical()).toBe(false);
        expect(named?.value()).toEqual(write(SEQUENCE, write(implicit(0), identifier)));
        serials.push(issued.serial());
    }
    // The serial is taken over the identifier too, and over nothing else that differs here.
    expect(serials[1]).not.toEqual(serials[0]);
    expect(serials[3]).toEqual(serials[0]);
});

test('a name outside the authority’s constraints is refused before anything is signed', async () => {
    const authority = Authority.of(issuer('ca', AUTHORITY, ON_EXAMPLE_ORG), KEY);
    const outside = (): unknown => authority.issue(sign, publicOf, asked('example.net'), CERTIFIED);
    expect(await refused(outside)).toBe('outside_constraints');
    // A subject is a name of attributes, which an excluded one of every name leaves no room for.
    const nameless = extension(
        '2.5.29.30',
        write(SEQUENCE, write(explicit(1), write(SEQUENCE, write(explicit(4), write(SEQUENCE))))),
    );
    const none = Authority.of(issuer('ca', AUTHORITY, nameless), KEY);
    const subject = (): unknown => none.issue(sign, publicOf, asked('example.org'), CERTIFIED);
    expect(await refused(subject)).toBe('outside_constraints');
    expect(signed).toEqual([]);
});

test('more names than are read are refused', async () => {
    const authority = Authority.of(issuer('ca', AUTHORITY), KEY);
    const issue = (count: number) => (): unknown => {
        const names = Array.from({ length: count }, () => Named.dns('a'));
        return authority.issue(sign, publicOf, SelfSigned.of(names), CERTIFIED);
    };
    expect(await refused(issue(MOST_NAMES))).toBeUndefined();
    expect(await refused(issue(MOST_NAMES + 1))).toBe('too_large');
    expect(signed).toHaveLength(1);
});

test('a certificate that may not issue is no authority', async () => {
    const usage = (bits: number): Bytes =>
        extension('2.5.29.15', write(BIT_STRING, Uint8Array.of(0, bits)));
    const of =
        (subject: string, ...extensions: readonly Bytes[]) =>
        (): unknown =>
            Authority.of(issuer(subject, ...extensions), KEY);
    expect(await refused(of('ca'))).toBe('not_an_authority');
    const none = extension('2.5.29.19', write(SEQUENCE));
    expect(await refused(of('ca', none))).toBe('not_an_authority');
    expect(await refused(of('ca', AUTHORITY, usage(0x80)))).toBe('not_an_authority');
    expect(await refused(of('', AUTHORITY))).toBe('not_an_authority');
    expect(await refused(of('ca', AUTHORITY, usage(0x04)))).toBeUndefined();
    const unread = extension('2.5.29.30', write(SEQUENCE));
    expect(await refused(of('ca', AUTHORITY, unread))).toBe('unreadable_constraints');
});

test('a key that is not the authority’s, or does not fit, issues nothing', async () => {
    const other = Certificate.read(certificate('ca', key(1), 'ca', key(1), [AUTHORITY]));
    const outside = asked('example.org');
    const unpaired = (): unknown =>
        Authority.of(other, KEY).issue(sign, publicOf, outside, CERTIFIED);
    expect(await refused(unpaired)).toBe('unpaired');
    const authority = Authority.of(issuer('ca', AUTHORITY), KEY);
    // The algorithm is the authority's key's, whatever key is certified, and is asked first.
    const ecdsa = outside.signedUnder('EcdsaP256Sha256');
    const refusing = (): Promise<PublicKey> =>
        Promise.reject(new CryptoError('refused', 'AUTHORITY_KEY'));
    expect(await refused(() => authority.issue(sign, refusing, ecdsa, CERTIFIED))).toBe(
        'algorithm',
    );
    expect(await refused(() => authority.issue(sign, refusing, outside, CERTIFIED))).toBe(
        'refused',
    );
    expect(signed).toEqual([]);
});
