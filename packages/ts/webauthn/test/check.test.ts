// A ceremony checked step by step: each step refuses what it checks, and lets the next step see
// what it takes, for a registration of `none` written here, for each format's vector with a member
// of its statement left out, and for an assertion of a passkey a ceremony lists among others.
import { sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { Document } from '@nightworksio/lunarlight-cbor';
import { describe, expect, test } from 'vitest';

import { text } from '../../tools/vectors.ts';
import {
    AuthenticationResponse,
    AuthenticatorData,
    Ceremony,
    CredentialRecord,
    RegistrationResponse,
    RelyingParty,
    WebAuthnError,
} from '../src/index.ts';
import {
    KEY,
    cborBytes,
    cborMap,
    cborText,
    fromHex,
    input,
    pairsOf,
    refusal,
    registering,
    withObject,
} from './make.ts';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-encoding';
import { quick } from '../../tools/quick.ts';
import { isOrigin } from '../src/origin.ts';

const NOW = new Date(1_800_000_000_000);
const CHALLENGE = new Uint8Array(16).fill(5);

/** What is written into a registration of `none`, each part where it is not the usual. */
interface Written {
    /** The authenticator data's flags. */
    readonly flags?: number;
    /** The passkey's id the authenticator data attests. */
    readonly id?: readonly number[];
    /** The passkey's id the response names. */
    readonly named?: readonly number[];
    /** What the authenticator data ends with, after the key. */
    readonly more?: readonly number[];
    /** The attestation's format. */
    readonly format?: string;
}

/**
 * What registering a passkey of `key` with an attestation of `none` answers, written as `written`
 * says: the attestation, or the kind it is refused with.
 */
async function registered(key: readonly number[], written: Written = {}): Promise<string> {
    const { flags = 0x45, id = [1, 2], more = [], format = 'none' } = written;
    const named = written.named ?? id;
    const party = RelyingParty.of({
        id: 'example.org',
        name: 'Example',
        origins: ['https://example.org'],
        formats: ['none', 'packed'],
    });
    const ceremony = Ceremony.fromJson(
        JSON.stringify({
            challenge: base64url(CHALLENGE),
            issued: 1_800_000_000,
            type: 'registration',
            user: 'AQ',
        }),
    );
    const authData = Uint8Array.from([
        ...sha256(utf8('example.org')),
        flags,
        0,
        0,
        0,
        0,
        ...new Array<number>(16).fill(0),
        id.length >> 8,
        id.length & 0xff,
        ...id,
        ...key,
        ...more,
    ]);
    const clientData = utf8(
        JSON.stringify({
            type: 'webauthn.create',
            challenge: base64url(CHALLENGE),
            origin: 'https://example.org',
        }),
    );
    const object = cborMap([
        [cborText('fmt'), cborText(format)],
        [cborText('attStmt'), [0xa0]],
        [cborText('authData'), cborBytes(authData)],
    ]);
    const response = new RegistrationResponse(
        Uint8Array.from(named),
        clientData,
        Uint8Array.from(object),
    );
    return party.register(ceremony, response, NOW).then(
        (done) => done.record.attestation,
        (error: unknown) => (error instanceof WebAuthnError ? error.kind : String(error)),
    );
}

describe('a registration', () => {
    test('of none is taken with no statement to check', async () => {
        expect(await registered([...KEY])).toBe('none');
    });

    test('attests a passkey, and names the one of the response', async () => {
        expect(await registered([...KEY], { flags: 0x05 })).toBe('authenticator_data');
        expect(await registered([...KEY], { named: [1, 3] })).toBe('id');
        expect(await registered([...KEY], { id: new Array<number>(1024).fill(1) })).toBe('id');
    });

    test('reads the key’s algorithm before the key, where the key names one as an integer', async () => {
        // A key that is no map, a map that names no algorithm, or one that names it by a text, is
        // refused as a key; one that names an algorithm not taken, as that.
        for (const key of ['01', 'a10102', 'a1036161', 'a10327']) {
            expect(await registered([...fromHex(key)]), key).toBe('public_key');
        }
        for (const key of ['a10320', 'a1033b7fffffffffffffff', 'a1031b7fffffffffffffff']) {
            expect(await registered([...fromHex(key)]), key).toBe('algorithm');
        }
        // Past what an `i64` holds, no algorithm is named, and the key is read.
        expect(await registered([...fromHex('a1033b8000000000000000')])).toBe('public_key');
        expect(await registered([...fromHex('a1031b8000000000000000')])).toBe('public_key');
    });

    test('names a format read here, and one the relying party allows', async () => {
        expect(await registered([...KEY], { format: 'android-safetynet' })).toBe(
            'unsupported_format',
        );
        expect(await registered([...KEY], { format: 'tpm' })).toBe('format_not_allowed');
    });

    test('hands back the extensions the authenticator answered with', async () => {
        expect(await registered([...KEY], { flags: 0xc5, more: [0xa0] })).toBe('none');
        expect(await registered([...KEY], { flags: 0xc5, more: [0x01] })).toBe(
            'authenticator_data',
        );
    });
});

describe('a statement', () => {
    /** What registering the vector at `path` answers with its statement's member `name` left out. */
    async function without(path: string, name: string): Promise<string> {
        const registration = registering(path);
        const object = registration.object.map(([member, value]): [number[], number[]] => {
            const statement = String.fromCharCode(...member.slice(1)) === 'attStmt';
            return [
                member,
                statement
                    ? cborMap(
                          pairsOf(Uint8Array.from(value)).filter(
                              ([field]) => String.fromCharCode(...field.slice(1)) !== name,
                          ),
                      )
                    : value,
            ];
        });
        const response = RegistrationResponse.fromJson(withObject(registration, object));
        return refusal(
            registration.party.register(
                Ceremony.fromJson(registration.ceremony),
                response,
                registration.now,
            ),
        );
    }

    test('of each format holds every member its format has', async () => {
        for (const [path, names] of [
            ['registration/spec/tpm-es256', ['ver', 'alg', 'x5c', 'sig', 'certInfo', 'pubArea']],
            ['registration/spec/android-key-in-software', ['alg', 'sig', 'x5c']],
            ['registration/spec/fido-u2f', ['sig', 'x5c']],
            ['registration/spec/apple', ['x5c']],
            ['registration/spec/packed-es256', ['alg', 'sig']],
        ] as const) {
            expect(await without(path, 'none of them'), path).toBe('taken');
            for (const name of names) {
                expect(await without(path, name), `${path} ${name}`).toBe('attestation_statement');
            }
        }
        // Without its chain, a packed statement is the passkey's own, which it did not sign.
        expect(await without('registration/spec/packed-es256', 'x5c')).toBe(
            'attestation_signature',
        );
    });

    test('of fido-u2f is of a passkey of ECDSA on P-256 alone', async () => {
        const registration = registering('registration/spec/fido-u2f');
        const key =
            fromBase64url(
                'pQECAzgiIAIhWDBIZr2LAdp4np64BuXqsFrlpjhUIparBXovG7zptY-KCLkXE5C1ijesf__CxfRYV9oiWDAqCwJMf0tyByoflr0wpyYarpVx3TmHDrKeVcCUHGsI6JYpoeoSFqpkzlfCgHvzkBo',
            ) ?? new Uint8Array();
        const object = registration.object.map(([member, value]): [number[], number[]] => {
            if (String.fromCharCode(...member.slice(1)) !== 'authData') {
                return [member, value];
            }
            const data = Document.read(Uint8Array.from(value)).root().bytes() ?? new Uint8Array();
            const id = AuthenticatorData.read(data).attested?.id.length ?? 0;
            return [member, cborBytes(Uint8Array.of(...data.subarray(0, 55 + id), ...key))];
        });
        const response = RegistrationResponse.fromJson(withObject(registration, object));
        expect(
            await refusal(
                registration.party.register(
                    Ceremony.fromJson(registration.ceremony),
                    response,
                    registration.now,
                ),
            ),
        ).toBe('attestation_algorithm');
    });
});

test('an assertion is of a passkey the ceremony allowed, any one of those it lists', async () => {
    const given = input('authentication/spec/none-es256');
    const party = RelyingParty.fromJson(text(given['configuration']));
    const response = AuthenticationResponse.fromJson(text(given['response']));
    const record = CredentialRecord.fromJson(text(given['record']));
    const ceremony = JSON.parse(text(given['ceremony'])) as Record<string, unknown>;
    const asked = (allowed: readonly string[]) =>
        refusal(
            party.authenticate(
                Ceremony.fromJson(JSON.stringify({ ...ceremony, allowed })),
                response,
                record,
                NOW,
            ),
        );
    const id = base64url(record.id);
    expect(await asked(['AQ', id])).toBe('taken');
    expect(await asked([id, 'AQ'])).toBe('taken');
    expect(await asked(['AQ'])).toBe('not_allowed');
});

test('an origin of ten million characters is refused without running out of stack', () => {
    const text = '\u4e00'.repeat(quick(10_000_000, 100_000));
    expect([isOrigin(`https://${text}`, false), isOrigin(`https://a:${text}`, false)]).toEqual([
        false,
        false,
    ]);
});
