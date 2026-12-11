// What the vectors do not reach: the API around them, the refusals of the verifier, and the
// bounds each reader keeps.
import { inspect } from 'node:util';

import { hex, utf8 } from '@nightworksio/lunarlight-bytes';
import { CryptoError, KeyError, base64url } from '@nightworksio/lunarlight-crypto';
import { codes } from '@nightworksio/lunarlight-problem';
import { describe, expect, test } from 'vitest';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import {
    AuthenticationResponse,
    AuthenticatorData,
    Ceremony,
    CredentialRecord,
    KINDS,
    RegistrationResponse,
    RelyingParty,
    WebAuthnError,
    says,
} from '../src/index.ts';
import { fromUuid, uuid } from '../src/encoding.ts';
import { isDomain, isOrigin } from '../src/origin.ts';
import { cases } from './cases.ts';
import { thrown } from './thrown.ts';

/** The input of the vector at `path`. */
function input(path: string): Fields {
    const found = cases().find((vector) => vector.path === `${path}.json`);
    if (found === undefined) {
        throw new Error(`no vector ${path}`);
    }
    return fields(found.input);
}

/** The kind `promise` is refused with. */
async function refusal(promise: Promise<unknown>): Promise<string> {
    try {
        await promise;
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : String(error);
    }
    return 'taken';
}

const PARTY = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };
const NOW = new Date(1_800_000_000_000);

describe('a relying party', () => {
    test('is built from settings with the safe defaults, and refused where they could not hold', () => {
        const party = RelyingParty.of(PARTY);
        expect([party.id(), party.origins(), party.algorithms()]).toEqual([
            'example.org',
            ['https://example.org'],
            [-8, -7, -35, -257, -37, -48, -49, -50],
        ]);
        expect(thrown(() => RelyingParty.of({ ...PARTY, id: 'Example.org' }))).toBe('rp_id');
        expect(thrown(() => RelyingParty.of({ ...PARTY, name: '' }))).toBe('user');
        expect(thrown(() => RelyingParty.of({ ...PARTY, name: 'é'.repeat(513) }))).toBe('user');
        expect(thrown(() => RelyingParty.of({ ...PARTY, origins: [] }))).toBe('origins');
        expect(thrown(() => RelyingParty.of({ ...PARTY, topOrigins: ['http://a.example'] }))).toBe(
            'top_origins',
        );
        expect(thrown(() => RelyingParty.of({ ...PARTY, algorithms: [-7, -7] }))).toBe(
            'algorithms',
        );
        expect(thrown(() => RelyingParty.of({ ...PARTY, formats: [] }))).toBe('formats');
        expect(thrown(() => RelyingParty.of({ ...PARTY, lifetime: 29 }))).toBe('lifetime');
        expect(thrown(() => RelyingParty.of({ ...PARTY, lifetime: 30 }))).toBe('taken');
        expect(thrown(() => RelyingParty.fromJson(new Uint8Array(65 * 1024)))).toBe(
            'configuration',
        );
    });

    test('takes each setting only as what it is, and keeps a frozen copy of each list', () => {
        const refused = (more: Record<string, unknown>) =>
            thrown(() => RelyingParty.of({ ...PARTY, ...more }));
        for (const more of [
            { id: 7 },
            { name: ['Example'] },
            { origins: 'https://example.org' },
            { origins: [7] },
            { topOrigins: {} },
            { userVerification: 'Required' },
            { discoverable: 'yes' },
            { algorithms: [-7, '-8'] },
            { algorithms: [-7.5] },
            { algorithms: -7 },
            { formats: [7] },
            { roots: [] },
            { roots: 7 },
            { roots: { packed: 'root' } },
            { roots: { packed: ['root'] } },
            { unrooted: 'Allowed' },
            { keystore: 'cloud' },
            { counter: 'decreasing' },
            { backup: true },
            { lifetime: Number.NaN },
            { lifetime: '300' },
            { lifetime: 300.5 },
            { lifetime: -1 },
        ]) {
            expect(refused(more), JSON.stringify(more)).toBe('configuration');
        }
        expect(refused({ formats: ['none', 'android-safetynet'] })).toBe('formats');
        expect(refused({ roots: { 'android-safetynet': [] } })).toBe('roots');
        expect(refused({ lifetime: 2 ** 40 })).toBe('lifetime');
        expect(refused({ roots: { packed: [] }, lifetime: 0 })).toBe('lifetime');
        // The words are read before anything is checked, as the crate reads every member first.
        expect(refused({ id: 'Example.org', backup: 'never' })).toBe('configuration');
        const origins = ['https://example.org'];
        const algorithms = [-7];
        const party = RelyingParty.of({ ...PARTY, origins, algorithms });
        origins.push('https://evil.example');
        algorithms.push(-8);
        expect([party.origins(), party.algorithms()]).toEqual([['https://example.org'], [-7]]);
        expect([Object.isFrozen(party.origins()), Object.isFrozen(party.algorithms())]).toEqual([
            true,
            true,
        ]);
    });

    test('begins and checks a ceremony at a moment a timestamp holds alone', async () => {
        const party = RelyingParty.of(PARTY);
        const invalid = new Date(Number.NaN);
        expect(thrown(() => party.beginAuthentication(invalid))).toBe(
            'RangeError: Invalid Date is no moment a timestamp holds',
        );
        const user = { id: new Uint8Array([1]), name: 'a', displayName: '' };
        expect(thrown(() => party.beginRegistration(new Date(8.64e15), user))).toMatch(
            /^RangeError: .* is no moment a timestamp holds$/u,
        );
        const authentication = input('authentication/spec/none-es256');
        const signing = RelyingParty.fromJson(text(authentication['configuration']));
        const record = CredentialRecord.fromJson(text(authentication['record']));
        const asked = AuthenticationResponse.fromJson(text(authentication['response']));
        const answered = Ceremony.fromJson(text(authentication['ceremony']));
        expect(await refusal(signing.authenticate(answered, asked, record, invalid))).toBe(
            'RangeError: Invalid Date is no moment a timestamp holds',
        );
    });

    test('draws its challenge from the host where it is handed no random bytes', () => {
        const party = RelyingParty.of(PARTY);
        const one = party.beginAuthentication(NOW);
        const two = party.beginRegistration(NOW, {
            id: new Uint8Array([1]),
            name: 'a',
            displayName: '',
        });
        expect(one.ceremony().isRegistration()).toBe(false);
        expect(two.ceremony().isRegistration()).toBe(true);
        expect(one.ceremony().issued()).toBe(1_800_000_000);
        expect(one.options()).not.toBe(two.options());
        expect(String(two.ceremony())).toBe(
            'Ceremony { registration: true, issued: 1800000000, .. }',
        );
    });

    test('shows a ceremony begun by its ceremony alone, not by its challenge or its user', () => {
        const begun = RelyingParty.of(PARTY).beginRegistration(
            NOW,
            { id: utf8('handle'), name: 'ada@example.org', displayName: 'Ada Lovelace' },
            [],
            (bytes) => bytes.fill(0xab),
        );
        const shown = [String(begun), JSON.stringify(begun), inspect(begun)].join('\n');
        expect(String(begun)).toBe(
            'Begun { ceremony: Ceremony { registration: true, issued: 1800000000, .. }, .. }',
        );
        for (const held of [
            base64url(new Uint8Array(32).fill(0xab)),
            'ada@example.org',
            'Ada',
            'aGFuZGxl',
        ]) {
            expect(begun.options()).toContain(held);
            expect(shown).not.toContain(held);
        }
    });
});

describe('a ceremony checked', () => {
    test('is refused as unverifiable where the verifier will not check it, and passes on another throw', async () => {
        const registration = input('registration/spec/packed-self-es256');
        const party = RelyingParty.fromJson(text(registration['configuration']));
        const ceremony = Ceremony.fromJson(text(registration['ceremony']));
        const response = RegistrationResponse.fromJson(text(registration['response']));
        const refused = new CryptoError('unsupported');
        const unsupported = () => Promise.reject(refused);
        const error = await party
            .register(ceremony, response, NOW, unsupported)
            .catch((thrown: unknown) => thrown);
        expect(error).toBeInstanceOf(WebAuthnError);
        expect([(error as WebAuthnError).kind, (error as WebAuthnError).crypto]).toEqual([
            'unverifiable',
            refused,
        ]);
        const broken = () => Promise.reject(new TypeError('broken'));
        expect(await refusal(party.register(ceremony, response, NOW, broken))).toBe(
            'TypeError: broken',
        );
        const authentication = input('authentication/spec/none-es256');
        const signing = RelyingParty.fromJson(text(authentication['configuration']));
        const record = CredentialRecord.fromJson(text(authentication['record']));
        const asked = AuthenticationResponse.fromJson(text(authentication['response']));
        const answered = Ceremony.fromJson(text(authentication['ceremony']));
        expect(await refusal(signing.authenticate(answered, asked, record, NOW, unsupported))).toBe(
            'unverifiable',
        );
        const signedIn = await signing.authenticate(answered, asked, record, NOW);
        expect([signedIn.userVerified, signedIn.counterRegressed, signedIn.extensions]).toEqual([
            false,
            false,
            undefined,
        ]);
    });

    test('reads the parts of a response handed over one by one', () => {
        const registration = new RegistrationResponse(
            new Uint8Array([1]),
            new Uint8Array(),
            new Uint8Array(),
        );
        expect([registration.id, registration.transports(), registration.discoverable()]).toEqual([
            new Uint8Array([1]),
            [],
            undefined,
        ]);
        const said = RegistrationResponse.fromJson(
            text(input('registration/spec/packed-self-es256')['response']),
        );
        expect(Object.isFrozen(said.transports())).toBe(true);
        const empty = new AuthenticationResponse(
            new Uint8Array([1]),
            new Uint8Array(),
            new Uint8Array(),
            new Uint8Array(),
            new Uint8Array(),
        );
        expect(empty.userHandle).toBeUndefined();
        const handed = new AuthenticationResponse(
            new Uint8Array([1]),
            new Uint8Array(),
            new Uint8Array(),
            new Uint8Array(),
            new Uint8Array([7]),
        );
        expect(handed.userHandle).toEqual(new Uint8Array([7]));
    });

    test('keeps a record whose key no longer reads from signing anybody in', () => {
        const record = CredentialRecord.fromJson(
            text(input('authentication/spec/none-es256')['record']),
        );
        const json = JSON.parse(record.toJson()) as Record<string, unknown>;
        const garbled = new CredentialRecord({
            ...json,
            id: record.id,
            user: record.user,
            key: new Uint8Array([0xa0]),
            algorithm: record.algorithm,
            signCount: 0,
            uvInitialized: false,
            backupEligible: true,
            backupState: true,
            transports: [],
            aaguid: record.aaguid,
            format: 'none',
            attestation: 'none',
            discoverable: undefined,
        });
        const error = thrown(() => garbled.publicKey());
        expect(error).toBe('public_key');
    });
});

test('authenticator data is read as its flags say', () => {
    const data = AuthenticatorData.read(
        new Uint8Array([...new Array<number>(32).fill(0xaa), 0x1d, 0, 0, 0, 7]),
    );
    expect([
        hex(data.rpIdHash),
        data.userPresent,
        data.userVerified,
        data.backupEligible,
        data.backupState,
        data.signCount,
        data.attested,
        data.extensions,
    ]).toEqual(['aa'.repeat(32), true, true, true, true, 7, undefined, undefined]);
    expect(thrown(() => AuthenticatorData.read(new Uint8Array(36)))).toBe('authenticator_data');
    const attested = new Uint8Array([
        ...new Array<number>(32).fill(0),
        0x41,
        0,
        0,
        0,
        0,
        ...new Array<number>(16).fill(0),
        0,
    ]);
    expect(thrown(() => AuthenticatorData.read(attested))).toBe('authenticator_data');
});

test('each kind is named and explained as the crate names and explains it', () => {
    expect(KINDS).toHaveLength(52);
    expect(KINDS.slice(0, 3)).toEqual(['configuration', 'rp_id', 'origins']);
    expect(KINDS.at(-1)).toBe('unverifiable');
    const { UNTAKEN: code } = codes('https://acme.example/errors', {
        UNTAKEN: { code: 'ACME-1', status: 422, title: 'Passkey refused', docs: 'Try again.' },
    });
    for (const kind of KINDS) {
        const error = new WebAuthnError(kind);
        expect([
            error.name,
            error.message,
            error.key,
            error.crypto,
            error.certificate,
            error.chain,
        ]).toEqual(['WebAuthnError', says(kind), undefined, undefined, undefined, undefined]);
        const problem = error.explain(code);
        expect([problem.code, problem.detail]).toEqual([code, says(kind)]);
        expect(problem.what).not.toBe('');
    }
    expect(new WebAuthnError('origin').explain(code).todo).toContain('probes it');
    expect(new WebAuthnError('lifetime').explain(code).todo).toContain('10 minutes');
    expect(new WebAuthnError('roots').explain(code).todo).toContain('reach none');
    const key = new KeyError('encoding');
    const read = new WebAuthnError('public_key', key);
    expect([read.key, read.crypto, read.cause, read.message]).toEqual([
        key,
        undefined,
        key,
        `${says('public_key')}: ${key.message}`,
    ]);
});

test('a domain, an origin and an AAGUID are written one way', () => {
    expect(['example.org', 'localhost', 'a-b.example'].every(isDomain)).toBe(true);
    expect(
        ['', 'example.org.', '-a.example', 'a.123', 'a'.repeat(64), `${'a.'.repeat(126)}ab`].some(
            isDomain,
        ),
    ).toBe(false);
    const app = `android:apk-key-hash:${base64url(new Uint8Array(32))}`;
    expect([isOrigin(app, true), isOrigin(app, false)]).toEqual([true, false]);
    for (const origin of [
        'https://example.org:8443',
        'http://localhost:3000',
        'http://a.localhost',
    ]) {
        expect(isOrigin(origin, false)).toBe(true);
    }
    for (const origin of [
        'https://example.org:443',
        'https://example.org:65536',
        'https://example.org:0',
        'http://example.org',
        'ftp://example.org',
    ]) {
        expect(isOrigin(origin, true)).toBe(false);
    }
    const bytes = Uint8Array.from({ length: 16 }, (_, at) => at * 17);
    expect(uuid(bytes)).toBe('00112233-4455-6677-8899-aabbccddeeff');
    expect(fromUuid('00112233-4455-6677-8899-aabbccddeeff')).toEqual(bytes);
    expect(fromUuid('00112233-4455-6677-8899-AABBCCDDEEFF')).toBeUndefined();
});
