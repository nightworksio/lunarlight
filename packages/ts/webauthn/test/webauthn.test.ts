// What the vectors do not reach: the API around them, the refusals of the verifier, and the
// bounds each reader keeps.
import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { CryptoError, KeyError, PublicKey, x509 } from '@nightworksio/lunarlight-crypto';
import { codes } from '@nightworksio/lunarlight-problem';
import { describe, expect, test, vi } from 'vitest';

import { text } from '../../tools/vectors.ts';
import {
    AuthenticationResponse,
    Ceremony,
    CredentialRecord,
    KINDS,
    type Kind,
    RegistrationResponse,
    RelyingParty,
    WebAuthnError,
    says,
} from '../src/index.ts';
import { coseKey, fromUuid } from '../src/encoding.ts';
import { isDomain, isOrigin } from '../src/origin.ts';
import { input, refusal } from './make.ts';
import { thrown } from './thrown.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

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
            { unnamedTop: 'Allowed' },
            { unnamedTop: true },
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

describe('a relying party’s settings', () => {
    const built = (more: object) => thrown(() => RelyingParty.of({ ...PARTY, ...more }));

    test('hold at their bounds, and not past them', () => {
        expect(built({ name: 'é'.repeat(512) })).toBe('taken');
        expect(built({ name: `${'é'.repeat(511)}ab` })).toBe('taken');
        expect(built({ name: `${'é'.repeat(511)}abc` })).toBe('user');
        expect(built({ lifetime: 600 })).toBe('taken');
        expect(built({ lifetime: 601 })).toBe('lifetime');
        expect(built({ origins: ['https://example.org', 'https://example.org'] })).toBe('origins');
        expect(built({ origins: ['https://example.org', 'https://a.example.org'] })).toBe('taken');
        expect(built({ topOrigins: ['https://a.example', 'https://a.example'] })).toBe(
            'top_origins',
        );
        expect(
            built({ topOrigins: [`android:apk-key-hash:${base64url(new Uint8Array(32))}`] }),
        ).toBe('top_origins');
        expect(built({ origins: [`android:apk-key-hash:${base64url(new Uint8Array(32))}`] })).toBe(
            'taken',
        );
        expect(built({ formats: ['packed', 'packed'] })).toBe('formats');
    });

    test('take the algorithms a passkey signs with alone', () => {
        expect(built({ algorithms: [-7, -8, -257] })).toBe('taken');
        // RSA over SHA-1, a shared key's, and none there is.
        for (const algorithm of [-65535, 5, 1234]) {
            expect(built({ algorithms: [-7, algorithm] }), String(algorithm)).toBe('algorithms');
        }
    });

    test('are given roots only where a chain is read', () => {
        expect(built({ roots: { none: [] } })).toBe('taken');
        expect(built({ roots: { tpm: [] } })).toBe('taken');
        expect(built({ roots: { compound: [] } })).toBe('taken');
    });

    test('ask the browser for the attestation as it was made only where a chain can vouch', () => {
        const asked = (more: object) =>
            (
                JSON.parse(
                    RelyingParty.of({ ...PARTY, ...more })
                        .beginRegistration(NOW, {
                            id: Uint8Array.of(1),
                            name: 'a',
                            displayName: '',
                        })
                        .options(),
                ) as { attestation: string }
            ).attestation;
        expect(asked({})).toBe('none');
        expect(asked({ formats: ['packed'], unrooted: 'allowed' })).toBe('direct');
        expect(asked({ formats: ['none', 'tpm'], unrooted: 'allowed' })).toBe('direct');
        expect(asked({ formats: ['none', 'compound'], unrooted: 'allowed' })).toBe('none');
    });

    test('begin a registration for a user within its bounds', () => {
        const party = RelyingParty.of(PARTY);
        const begun = (user: { id: Uint8Array; name: string; displayName: string }) =>
            thrown(() => party.beginRegistration(NOW, user));
        const user = {
            id: new Uint8Array(64),
            name: 'é'.repeat(512),
            displayName: 'é'.repeat(512),
        };
        expect(begun(user)).toBe('taken');
        expect(begun({ ...user, displayName: '' })).toBe('taken');
        expect(begun({ ...user, id: new Uint8Array(1) })).toBe('taken');
        for (const more of [
            { id: new Uint8Array(65) },
            { id: new Uint8Array() },
            { name: '' },
            { name: `${user.name}a` },
            { displayName: `${user.displayName}a` },
        ]) {
            expect(begun({ ...user, ...more }), JSON.stringify(more)).toBe('user');
        }
    });
});

describe('a ceremony checked', () => {
    test('is refused as unverifiable where the verifier will not check it, and passes on another throw', async () => {
        const registration = input('registration/spec/packed-self-es256');
        const party = RelyingParty.fromJson(text(registration['configuration']));
        const ceremony = Ceremony.fromJson(text(registration['ceremony']));
        const response = RegistrationResponse.fromJson(text(registration['response']));
        const refused = new CryptoError('unsupported', undefined, 'Ed25519');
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

    test('reads what it keeps and is handed as the bytes of its JSON as well as the text', () => {
        const json = text(input('registration/spec/packed-self-es256')['response']);
        expect(RegistrationResponse.fromJson(utf8(json)).id).toEqual(
            RegistrationResponse.fromJson(json).id,
        );
        const party = RelyingParty.of(PARTY);
        const kept = party.beginAuthentication(NOW).ceremony().toJson();
        expect(Ceremony.fromJson(utf8(kept)).toJson()).toBe(kept);
        const record = text(input('authentication/spec/none-es256')['record']);
        expect(CredentialRecord.fromJson(utf8(record)).toJson()).toBe(
            CredentialRecord.fromJson(record).toJson(),
        );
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

test('each kind is named and explained as the crate names and explains it', () => {
    expect(KINDS).toHaveLength(67);
    expect(KINDS.slice(0, 4)).toEqual(['configuration', 'rp_id', 'app_id', 'android_apps']);
    expect(KINDS.at(-1)).toBe('unverifiable');
    const { UNTAKEN: code } = codes('https://acme.example/errors', {
        UNTAKEN: { code: 'ACME-1', status: 422, title: 'Passkey refused', docs: 'Try again.' },
    });
    const sentences = new Set<string>();
    for (const kind of KINDS) {
        const error = new WebAuthnError(kind);
        expect([
            error.name,
            error.kind,
            error.message,
            error.cause,
            error.key,
            error.crypto,
            error.certificate,
            error.chain,
        ]).toEqual([
            'WebAuthnError',
            kind,
            says(kind),
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
        ]);
        sentences.add(says(kind));
        const problem = error.explain(code);
        expect([problem.code, problem.detail]).toEqual([code, says(kind)]);
        expect([error.said.id, problem.detailSaid?.id]).toEqual([
            `webauthn.kind.${kind}`,
            `webauthn.kind.${kind}`,
        ]);
        // What to do is of the same group as what happened.
        expect(problem.said?.todo.id).toBe(problem.said?.what.id.replace(/what$/, 'todo'));
        for (const part of [problem.what, problem.means, problem.todo]) {
            expect(part, kind).toMatch(/^[A-Z].*\.$/u);
        }
    }
    // Each kind says something of its own, and not nothing.
    expect(sentences.size).toBe(KINDS.length);
    expect([...sentences].every((sentence) => /^[a-zA-Z].*[a-z0-9]$/u.test(sentence))).toBe(true);
    const explained = (kind: Kind) => {
        const problem = new WebAuthnError(kind).explain(code);
        return [problem.what, problem.means, problem.todo];
    };
    // Each kind that is no refusal probed is explained apart, and the refusals probed alike: a
    // person is shown one refusal whatever the kind.
    const refused = explained('origin');
    expect(refused[2]).toContain('probes it');
    const whats = new Set(KINDS.map((kind) => explained(kind)[0]));
    const todos = new Set(KINDS.map((kind) => explained(kind)[2]));
    expect([whats.size, todos.size]).toEqual([23, 23]);
    // Not built, not begun, nothing checked, and refused.
    expect(new Set(KINDS.map((kind) => explained(kind)[1])).size).toBe(4);
    expect(explained('lifetime')[2]).toContain('10 minutes');
    expect(explained('roots')[2]).toContain('reach none');
    expect(explained('expired')).toEqual([
        'The challenge is not good at this time.',
        refused[1],
        'Begin the ceremony again.',
    ]);
});

test('a key that fails for what is no refusal of its bytes passes that on', () => {
    const broken = new RangeError('out of memory');
    const reading = vi.spyOn(PublicKey, 'fromCose').mockImplementation(() => {
        throw broken;
    });
    try {
        expect(() => coseKey(new Uint8Array([0xa0]))).toThrow(broken);
    } finally {
        reading.mockRestore();
    }
});

test('a refusal passes on the refusal of what it read, as what it is', () => {
    const key = new KeyError('encoding');
    const crypto = new CryptoError('unsupported', undefined, 'Ed25519');
    const certificate = new x509.X509Error('malformed');
    const chain = new x509.ChainError('no_root');
    const of = (kind: Kind, cause: KeyError | CryptoError | x509.X509Error | x509.ChainError) => {
        const error = new WebAuthnError(kind, cause);
        return [
            error.cause,
            error.message,
            error.key,
            error.crypto,
            error.certificate,
            error.chain,
        ];
    };
    expect(of('public_key', key)).toEqual([
        key,
        `${says('public_key')}: ${key.message}`,
        key,
        undefined,
        undefined,
        undefined,
    ]);
    expect(of('unverifiable', crypto)).toEqual([
        crypto,
        `${says('unverifiable')}: ${crypto.message}`,
        undefined,
        crypto,
        undefined,
        undefined,
    ]);
    expect(of('certificate', certificate).slice(2)).toEqual([
        undefined,
        undefined,
        certificate,
        undefined,
    ]);
    expect(of('chain', chain).slice(2)).toEqual([undefined, undefined, undefined, chain]);
});

test('a domain is written as a relying party’s id is', () => {
    for (const domain of [
        'example.org',
        'localhost',
        'a-b.example',
        'a.1.example',
        '1a.example',
        'x1',
        `${'a'.repeat(63)}.example`,
        `${'a.'.repeat(126)}a`,
    ]) {
        expect(isDomain(domain), domain).toBe(true);
    }
    for (const domain of [
        '',
        'example.org.',
        '.example.org',
        'a..example',
        '-a.example',
        'a-.example',
        'a.-b',
        'a.b-',
        'a.123',
        'a.b.123',
        '123',
        'a.0x7f',
        'a.0X',
        'A.example',
        'a_b.example',
        'a b.example',
        'a.example:443',
        'a'.repeat(64),
        `${'a.'.repeat(126)}ab`,
    ]) {
        expect(isDomain(domain), domain).toBe(false);
    }
});

test('an origin is written as a browser writes one', () => {
    const app = `android:apk-key-hash:${base64url(new Uint8Array(32))}`;
    expect([isOrigin(app, true), isOrigin(app, false)]).toEqual([true, false]);
    for (const other of [
        `android:apk-key-hash:${base64url(new Uint8Array(31))}`,
        `android:apk-key-hash:${base64url(new Uint8Array(33))}`,
        'android:apk-key-hash:*',
        `x${app}`,
    ]) {
        expect(isOrigin(other, true), other).toBe(false);
    }
    for (const origin of [
        'https://example.org',
        'https://example.org:8443',
        'https://example.org:80',
        'https://example.org:1',
        'https://example.org:65535',
        'http://localhost',
        'http://localhost:3000',
        'http://localhost:443',
        'http://a.localhost',
        'http://a.b.localhost:8080',
    ]) {
        expect(isOrigin(origin, false), origin).toBe(true);
    }
    for (const origin of [
        'https://example.org:443',
        'https://example.org:65536',
        'https://example.org:100000',
        'https://example.org:0',
        'https://example.org:080',
        'https://example.org:',
        'https://example.org:a',
        'https://example.org:8443:1',
        'https://example.org/',
        'https://Example.org',
        'https://',
        'http://localhost:80',
        'http://example.org',
        'http://alocalhost',
        'http://localhost.example',
        'ftp://example.org',
        'https:/example.org',
        ' https://example.org',
        'https://example.org ',
        'xhttps://example.org',
    ]) {
        expect(isOrigin(origin, true), origin).toBe(false);
    }
});

test('an AAGUID is written as a UUID in lower case alone', () => {
    const bytes = Uint8Array.from({ length: 16 }, (_, at) => at * 17);
    expect(fromUuid('00112233-4455-6677-8899-aabbccddeeff')).toEqual(bytes);
    expect(fromUuid('00112233-4455-6677-8899-AABBCCDDEEFF')).toBeUndefined();
    expect(fromUuid('00112233445566778899aabbccddeeff')).toBeUndefined();
});

test('the refusal one passes on is private in what it says', () => {
    const error = new WebAuthnError('chain', new x509.ChainError('no_root'));
    expect(JSON.parse(JSON.stringify(error.said))).toEqual({
        id: 'said.joined.because_withheld',
        arguments: { what: { id: 'webauthn.kind.chain', arguments: {} }, reason: null },
    });
    expect(error.said.given[1]?.argument).toMatchObject({
        value: { id: 'crypto.chain.no_root' },
    });
});
