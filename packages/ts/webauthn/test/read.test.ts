// Each reader refuses at the check that does not hold, and at nothing else: the authenticator data
// at the read that runs out, and the JSON of the client data, a response, a record and a ceremony
// at the member that is missing or not of its type, each beside the one that is taken.
import { sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { describe, expect, test } from 'vitest';

import { checkClientData } from '../src/clientData.ts';
import {
    AuthenticationResponse,
    AuthenticatorData,
    Ceremony,
    CredentialRecord,
    MOST_CEREMONY_BYTES,
    MOST_CLIENT_DATA_BYTES,
    MOST_CONFIGURATION_BYTES,
    MOST_RECORD_BYTES,
    MOST_RESPONSE_BYTES,
    RegistrationResponse,
    RelyingParty,
} from '../src/index.ts';
import { JsonObject } from '../src/object.ts';
import { type Configuration, built } from '../src/settings.ts';
import { KEY, cborMap, cborText } from './make.ts';
import { answered, thrown } from './thrown.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

const PARTY = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };

/** `json` with spaces after its first character, to `length` bytes in all. */
function padded(json: string, length: number): string {
    return `${json.slice(0, 1)}${' '.repeat(length - json.length)}${json.slice(1)}`;
}

/** `base` with `more` written over it, a member set to `undefined` left out. */
function changed(
    base: Readonly<Record<string, unknown>>,
    more: Readonly<Record<string, unknown>>,
): string {
    return JSON.stringify({ ...base, ...more });
}

describe('the authenticator data', () => {
    const fixed = (flags: number, count = [0, 0, 0, 7]) => [
        ...sha256(utf8('example.org')),
        flags,
        ...count,
    ];
    const attested = (id: readonly number[], key: readonly number[]) => [
        ...new Array<number>(16).fill(0xaa),
        id.length >> 8,
        id.length & 0xff,
        ...id,
        ...key,
    ];
    const read = (bytes: readonly number[]) =>
        thrown(() => AuthenticatorData.read(Uint8Array.from(bytes)));

    test('says each flag apart, and its counter as an unsigned number', () => {
        const none = AuthenticatorData.read(Uint8Array.from(fixed(0, [0xff, 0xff, 0xff, 0xff])));
        expect([
            none.userPresent,
            none.userVerified,
            none.backupEligible,
            none.backupState,
            none.signCount,
            none.rpIdHash,
        ]).toEqual([false, false, false, false, 0xffff_ffff, sha256(utf8('example.org'))]);
        const said = (flags: number) => {
            const data = AuthenticatorData.read(Uint8Array.from(fixed(flags)));
            return [data.userPresent, data.userVerified, data.backupEligible, data.backupState];
        };
        expect(said(0x01)).toEqual([true, false, false, false]);
        expect(said(0x04)).toEqual([false, true, false, false]);
        expect(said(0x08)).toEqual([false, false, true, false]);
        expect(said(0x10)).toEqual([false, false, false, true]);
        // The two bits left for later are passed over.
        expect(said(0x22)).toEqual([false, false, false, false]);
    });

    test('is read from a copy of what it is handed', () => {
        const given = Uint8Array.from(fixed(0x41, [0, 0, 0, 1]).concat(attested([1, 2], [...KEY])));
        const data = AuthenticatorData.read(given);
        given.fill(0);
        expect([
            data.signCount,
            data.attested?.id,
            data.attested?.key,
            data.attested?.aaguid,
        ]).toEqual([1, Uint8Array.of(1, 2), KEY, new Uint8Array(16).fill(0xaa)]);
        expect(data.rpIdHash).toEqual(sha256(utf8('example.org')));
    });

    test('attests a passkey only as written in full', () => {
        const whole = fixed(0x41).concat(attested([1, 2, 3], [...KEY]));
        expect(read(whole)).toBe('taken');
        for (let cut = 0; cut < whole.length; cut += 1) {
            expect(read(whole.slice(0, cut)), String(cut)).toBe('authenticator_data');
        }
        // A key that is no CBOR, a key with a byte after it, and an id longer than what follows.
        expect(read(fixed(0x41).concat(attested([1], [0xff])))).toBe('authenticator_data');
        expect(read([...whole, 0])).toBe('authenticator_data');
        expect(read([...fixed(0x41), ...new Array<number>(16).fill(0), 0xff, 0xff, 1])).toBe(
            'authenticator_data',
        );
        // A key is any CBOR item here, and is read as a key later.
        expect(
            AuthenticatorData.read(Uint8Array.from(fixed(0x41).concat(attested([], [0x01]))))
                .attested?.key,
        ).toEqual(Uint8Array.of(1));
    });

    test('ends with the extensions, a map of them named by text, only where its flag says', () => {
        const extensions = (...bytes: number[]) => {
            const data = AuthenticatorData.read(Uint8Array.from([...fixed(0x81), ...bytes]));
            return data.extensions;
        };
        const named = cborMap([[cborText('credProps'), [0xf5]]]);
        expect(extensions(...named)).toEqual(Uint8Array.from(named));
        expect(extensions(0xa0)).toEqual(Uint8Array.of(0xa0));
        for (const bytes of [
            [],
            [0x01],
            [0x80],
            [0xa1, 0x01, 0x02],
            // A name that is no text, beside one that is, in CBOR's order of keys.
            cborMap([
                [[0x02], [0x03]],
                [cborText('a'), [0x01]],
            ]),
            [...named, 0x00],
            [0xff],
            // Deeper than the extensions are read.
            [0xa1, 0x61, 0x61, 0x81, 0x81, 0x80],
        ]) {
            expect(read([...fixed(0x81), ...bytes]), JSON.stringify(bytes)).toBe(
                'authenticator_data',
            );
        }
        expect(read([...fixed(0x01), ...named])).toBe('authenticator_data');
        expect(read([...fixed(0x01), 0x00])).toBe('authenticator_data');
        const both = AuthenticatorData.read(
            Uint8Array.from([...fixed(0xc1), ...attested([9], [...KEY]), ...named]),
        );
        expect([both.attested?.id, both.attested?.key, both.extensions]).toEqual([
            Uint8Array.of(9),
            KEY,
            Uint8Array.from(named),
        ]);
    });
});

describe('the client data', () => {
    const challenge = new Uint8Array(16).fill(3);
    const base = {
        type: 'webauthn.get',
        challenge: base64url(challenge),
        origin: 'https://example.org',
    };
    const checked = (json: string, more: Partial<Configuration> = {}) =>
        thrown(() => {
            checkClientData(built({ ...PARTY, ...more }), utf8(json), 'webauthn.get', challenge);
        });

    test('holds its type, challenge and origin as text, and the rest each of its type', () => {
        expect(checked(JSON.stringify(base))).toBe('taken');
        expect(checked(changed(base, { crossOrigin: false, extra: [1] }))).toBe('taken');
        for (const more of [
            { type: 7 },
            { type: undefined },
            { challenge: 7 },
            { challenge: undefined },
            { origin: ['https://example.org'] },
            { origin: undefined },
            { crossOrigin: 'false' },
            { crossOrigin: null },
            { topOrigin: 7 },
            { topOrigin: null },
        ]) {
            expect(checked(changed(base, more)), JSON.stringify(more)).toBe('client_data');
        }
        for (const json of ['[]', '"a"', '{', '']) {
            expect(checked(json), json).toBe('client_data');
        }
    });

    test('is read within its bound', () => {
        const json = JSON.stringify(base);
        expect(checked(padded(json, MOST_CLIENT_DATA_BYTES))).toBe('taken');
        expect(checked(padded(json, MOST_CLIENT_DATA_BYTES + 1))).toBe('client_data');
    });

    test('is checked in order: its type, its challenge, its origin, then its frame', () => {
        expect(checked(changed(base, { type: 'webauthn.create', challenge: '' }))).toBe('type');
        expect(checked(changed(base, { challenge: 'AA', origin: 'x' }))).toBe('challenge');
        expect(checked(changed(base, { origin: 'https://evil.example', crossOrigin: true }))).toBe(
            'origin',
        );
        const top = { topOrigins: ['https://top.example'] };
        expect(checked(changed(base, { crossOrigin: true }))).toBe('cross_origin');
        // A browser that does not name the page it ran on is refused, unless the relying party
        // takes one; one not framed need name none.
        expect(checked(changed(base, { crossOrigin: true }), top)).toBe('top_origin');
        expect(checked(changed(base, { crossOrigin: false }), top)).toBe('taken');
        const unnamed = { ...top, unnamedTop: 'allowed' } as const;
        expect(checked(changed(base, { crossOrigin: true }), unnamed)).toBe('taken');
        const elsewhere = changed(base, { crossOrigin: true, topOrigin: 'https://else.example' });
        expect(checked(elsewhere, unnamed)).toBe('top_origin');
        expect(checked(changed(base, { crossOrigin: true }), { unnamedTop: 'allowed' })).toBe(
            'cross_origin',
        );
        expect(
            checked(changed(base, { crossOrigin: true, topOrigin: 'https://top.example' }), top),
        ).toBe('taken');
        expect(checked(changed(base, { topOrigin: 'https://top.example' }))).toBe('top_origin');
        expect(checked(changed(base, { topOrigin: 'https://top.example' }), top)).toBe('taken');
        expect(checked(changed(base, { topOrigin: 'https://else.example' }), top)).toBe(
            'top_origin',
        );
    });
});

describe('a response', () => {
    const registration = {
        id: 'AQI',
        rawId: 'AQI',
        type: 'public-key',
        response: { clientDataJSON: 'e30', attestationObject: 'oA' },
    };
    const registered = (json: string) =>
        answered(() => {
            const read = RegistrationResponse.fromJson(json);
            return [
                read.id,
                read.clientData,
                read.attestationObject,
                read.transports(),
                read.discoverable(),
            ];
        });
    const said = (response: unknown, extensions?: unknown) => {
        const read = registered(
            changed(registration, {
                response: { ...registration.response, ...(response as object) },
                clientExtensionResults: extensions,
            }),
        );
        return typeof read === 'string' ? read : read.slice(3);
    };

    test('of a registration is read from its JSON, each member of its type', () => {
        expect(registered(JSON.stringify(registration))).toEqual([
            Uint8Array.of(1, 2),
            utf8('{}'),
            Uint8Array.of(0xa0),
            [],
            undefined,
        ]);
        for (const more of [
            { id: undefined },
            { id: 7 },
            { id: '', rawId: '' },
            { id: 'AQI=', rawId: 'AQI=' },
            { rawId: undefined },
            { rawId: 'AQ' },
            { type: undefined },
            { type: 'public_key' },
            { response: undefined },
            { response: 'e30' },
            { response: { attestationObject: 'oA' } },
            { response: { clientDataJSON: 'e30' } },
            { response: { clientDataJSON: 'e30', attestationObject: 7 } },
            { clientExtensionResults: [] },
            { clientExtensionResults: null },
        ]) {
            expect(registered(changed(registration, more)), JSON.stringify(more)).toBe('response');
        }
        for (const json of ['[]', '{', '']) {
            expect(registered(json)).toBe('response');
        }
    });

    test('of a registration keeps the transports and what the browser says of finding the passkey', () => {
        expect(said({ transports: ['usb', 'nfc'] }, {})).toEqual([['usb', 'nfc'], undefined]);
        expect(said({ transports: [] }, { credProps: {} })).toEqual([[], undefined]);
        expect(said({}, { credProps: { rk: false } })).toEqual([[], false]);
        expect(said({}, { credProps: { rk: true }, more: 1 })).toEqual([[], true]);
        // A transport written as no transport's name is, given twice, or past the most kept, is
        // passed over.
        const many = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'];
        expect(said({ transports: ['usb', 'USB', 'usb', 'x'.repeat(33), ...many] })).toEqual([
            ['usb', ...many.slice(0, 7)],
            undefined,
        ]);
        for (const [response, extensions] of [
            [{ transports: 'usb' }, undefined],
            [{ transports: ['usb', 7] }, undefined],
            [{ transports: null }, undefined],
            [{}, { credProps: true }],
            [{}, { credProps: null }],
            [{}, { credProps: { rk: 'true' } }],
            [{}, { credProps: { rk: null } }],
        ]) {
            expect(said(response, extensions), JSON.stringify([response, extensions])).toBe(
                'response',
            );
        }
    });

    test('is read within its bound', () => {
        const json = JSON.stringify(registration);
        expect(registered(padded(json, MOST_RESPONSE_BYTES))).not.toBe('response');
        expect(registered(padded(json, MOST_RESPONSE_BYTES + 1))).toBe('response');
    });

    const authentication = {
        id: 'AQI',
        rawId: 'AQI',
        type: 'public-key',
        response: { clientDataJSON: 'e30', authenticatorData: 'AA', signature: 'AQ' },
    };
    const asserted = (response: Readonly<Record<string, unknown>>) =>
        answered(() => {
            const read = AuthenticationResponse.fromJson(
                changed(authentication, { response: { ...authentication.response, ...response } }),
            );
            return [
                read.id,
                read.clientData,
                read.authenticatorData,
                read.signature,
                read.userHandle,
            ];
        });

    test('of an authentication is read from its JSON, its user handle where one is given', () => {
        expect(asserted({})).toEqual([
            Uint8Array.of(1, 2),
            utf8('{}'),
            Uint8Array.of(0),
            Uint8Array.of(1),
            undefined,
        ]);
        expect(asserted({ userHandle: null })[4]).toBeUndefined();
        expect(asserted({ userHandle: '' })[4]).toBeUndefined();
        expect(asserted({ userHandle: 'Bw' })[4]).toEqual(Uint8Array.of(7));
        for (const response of [
            { userHandle: 7 },
            { userHandle: '*' },
            { clientDataJSON: undefined },
            { authenticatorData: undefined },
            { signature: undefined },
            { signature: 'AQ==' },
        ]) {
            expect(asserted(response), JSON.stringify(response)).toBe('response');
        }
        expect(
            thrown(() => AuthenticationResponse.fromJson(changed(authentication, { id: 'AQ' }))),
        ).toBe('response');
    });
});

describe('a record', () => {
    const base = JSON.parse(
        '{"aaguid":"8446ccb9-ab1d-b374-750b-2367ff6f3a1f","algorithm":-7,"attestation":"none","backup_eligible":true,"backup_state":true,"discoverable":null,"format":"none","id":"-R85HbTJsv3g6nAYnLo_tj9Xm6YSKzOtlP8-wzAIS-Q","key":"pQECAyYgASFYIK_voW-XypstI-uGzLZAmNINuQhWBi6yScM6m2cvJt9hIlggkwpWuHovymYzSwNFir-HlxfBLMaO1zKQry4mZHlrkiA","sign_count":0,"transports":[],"user":"dXNlcg","uv_initialized":false}',
    ) as Record<string, unknown>;
    const read = (json: string) =>
        answered(() => JSON.parse(CredentialRecord.fromJson(json).toJson()) as unknown);
    const withMembers = (more: Readonly<Record<string, unknown>>) => read(changed(base, more));
    const bytes = (length: number) => base64url(new Uint8Array(length).fill(1));

    test('is read back as it was written', () => {
        expect(read(JSON.stringify(base))).toEqual(base);
        expect(withMembers({ discoverable: undefined })).toEqual(base);
        expect(withMembers({ discoverable: true, more: 1 })).toEqual({
            ...base,
            discoverable: true,
        });
        expect(withMembers({ discoverable: false })).toEqual({ ...base, discoverable: false });
        const most = {
            id: bytes(1023),
            user: bytes(64),
            sign_count: 0xffff_ffff,
            transports: ['a', 'b-1', 'c', 'd', 'e', 'f', 'g', 'x'.repeat(32)],
        };
        expect(withMembers(most)).toEqual({ ...base, ...most });
        expect(withMembers({ id: bytes(1), user: bytes(1) })).toEqual({
            ...base,
            id: bytes(1),
            user: bytes(1),
        });
    });

    test('is refused where a member is missing or not of its type', () => {
        for (const name of Object.keys(base).filter((one) => one !== 'discoverable')) {
            expect(withMembers({ [name]: undefined }), name).toBe('record');
            expect(withMembers({ [name]: {} }), name).toBe('record');
        }
        for (const more of [
            { discoverable: 'yes' },
            { id: '' },
            { id: bytes(1024) },
            { id: 'AQ==' },
            { user: '' },
            { user: bytes(65) },
            { key: 'pQ' },
            { key: `${String(base['key']).slice(0, -3)}kiAA` },
            { algorithm: -8 },
            { algorithm: 2 ** 53 },
            { algorithm: '-7' },
            { sign_count: -1 },
            { sign_count: 2 ** 32 },
            { uv_initialized: 'false' },
            { backup_eligible: null },
            { backup_state: 1 },
            { transports: ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'] },
            { transports: ['usb', 'usb'] },
            { transports: ['USB'] },
            { transports: ['usB'] },
            { transports: ['Usb'] },
            { transports: [''] },
            { transports: ['x'.repeat(33)] },
            { transports: [7] },
            { transports: 'usb' },
            { aaguid: '8446CCB9-AB1D-B374-750B-2367FF6F3A1F' },
            { format: 'android-safetynet' },
            { attestation: 'basic' },
        ]) {
            expect(withMembers(more), JSON.stringify(more)).toBe('record');
        }
        const json = JSON.stringify(base);
        for (const written of ['-7.0', '-7e0', '-0.7e1']) {
            expect(read(json.replace('-7', written)), written).toBe('record');
        }
        for (const written of ['[]', '{', '']) {
            expect(read(written)).toBe('record');
        }
    });

    test('is read within its bound', () => {
        const json = JSON.stringify(base);
        expect(read(padded(json, MOST_RECORD_BYTES))).toEqual(base);
        expect(read(padded(json, MOST_RECORD_BYTES + 1))).toBe('record');
    });
});

describe('a ceremony', () => {
    const challenge = base64url(new Uint8Array(16).fill(1));
    const registration = { challenge, issued: 1_800_000_000, type: 'registration', user: 'AQ' };
    const authentication = {
        allowed: ['AQ'],
        challenge,
        issued: 1_800_000_000,
        type: 'authentication',
    };
    const read = (json: string) =>
        answered(() => JSON.parse(Ceremony.fromJson(json).toJson()) as unknown);
    const bytes = (length: number) => base64url(new Uint8Array(length).fill(1));

    test('is read back as it was written', () => {
        expect(read(JSON.stringify(registration))).toEqual(registration);
        expect(read(JSON.stringify(authentication))).toEqual(authentication);
        for (const more of [{ challenge: bytes(256), user: bytes(64) }, { user: bytes(1) }]) {
            expect(read(changed(registration, more))).toEqual({ ...registration, ...more });
        }
        const most = {
            allowed: [bytes(1023), ...new Array<string>(63).fill('AQ')],
            issued: 1,
        };
        expect(read(changed(authentication, most))).toEqual({ ...authentication, ...most });
        expect(read(changed(authentication, { allowed: [] }))).toEqual({
            ...authentication,
            allowed: [],
        });
    });

    test('is refused where a member is missing or not of its type', () => {
        for (const more of [
            { challenge: undefined },
            { challenge: bytes(15) },
            { challenge: bytes(257) },
            { challenge: 7 },
            { issued: undefined },
            { issued: 1.5 },
            { issued: '1' },
            { type: undefined },
            { type: 'authentication' },
            { type: 'Registration' },
            { user: undefined },
            { user: '' },
            { user: bytes(65) },
            { user: 'AQ==' },
        ]) {
            expect(read(changed(registration, more)), JSON.stringify(more)).toBe('ceremony');
        }
        for (const more of [
            { allowed: undefined },
            { allowed: 'AQ' },
            { allowed: [''] },
            { allowed: [7] },
            { allowed: [bytes(1024)] },
            { allowed: new Array<string>(65).fill('AQ') },
            { type: 'registration' },
        ]) {
            expect(read(changed(authentication, more)), JSON.stringify(more)).toBe('ceremony');
        }
        for (const json of ['[]', '{', '']) {
            expect(read(json)).toBe('ceremony');
        }
    });

    test('is read within its bound', () => {
        const json = JSON.stringify(registration);
        expect(read(padded(json, MOST_CEREMONY_BYTES))).toEqual(registration);
        expect(read(padded(json, MOST_CEREMONY_BYTES + 1))).toBe('ceremony');
    });
});

test('a configuration is read within its bound, of the members a configuration has', () => {
    const json = JSON.stringify(PARTY);
    const read = (written: string) => thrown(() => RelyingParty.fromJson(written));
    expect(read(padded(json, MOST_CONFIGURATION_BYTES))).toBe('taken');
    expect(read(padded(json, MOST_CONFIGURATION_BYTES + 1))).toBe('configuration');
    expect(read(changed(PARTY, { more: 1 }))).toBe('configuration');
    expect(read(changed(PARTY, { id: undefined }))).toBe('configuration');
    expect(read(changed(PARTY, { name: 7 }))).toBe('configuration');
    expect(read(changed(PARTY, { lifetime: 2 ** 64 - 1 }))).toBe('configuration');
    expect(
        read(
            '{"id":"example.org","name":"Example","origins":["https://example.org"],"lifetime":18446744073709551615}',
        ),
    ).toBe('lifetime');
    expect(read(changed(PARTY, { lifetime: 600 }))).toBe('taken');
    expect(read(changed(PARTY, { lifetime: 601 }))).toBe('lifetime');
    expect(read(changed(PARTY, { algorithms: [-7, 2 ** 63] }))).toBe('configuration');
    expect(read(changed(PARTY, { roots: { packed: [] }, top_origins: [] }))).toBe('taken');
});

test('a member is read where the object holds it as its own, and never one it inherits', () => {
    const object = JsonObject.of({ own: 'x' }, 'configuration');
    expect([object.value('own'), object.value('constructor'), object.value('toString')]).toEqual([
        'x',
        undefined,
        undefined,
    ]);
    expect(() => object.text('toString')).toThrow(
        expect.objectContaining({ kind: 'configuration' }),
    );
});
