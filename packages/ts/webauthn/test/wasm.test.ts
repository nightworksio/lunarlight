// What the package hands a module and how it reads the answers, with a module of its own making that
// answers with the package's own code: every ceremony of the vectors, the relying party's settings
// written as the crate reads them, and the module's refusals read as the package's.
import { Fault } from '@nightworksio/lunarlight-handoff';
import { afterEach, describe, expect, test } from 'vitest';

import { type Exports, counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import {
    AuthenticationResponse,
    Ceremony,
    CredentialRecord,
    RegistrationResponse,
    RelyingParty,
    WebAuthnError,
    requireWasm,
    useWasm,
    whyNot,
} from '../src/index.ts';
import { readConfiguration, writtenConfiguration } from '../src/settings.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';
import { configured, fake } from './fake.ts';
import { thrown } from './thrown.ts';

/** The kinds of case the module answers, each of which reaches it. */
const HANDED = [
    'configuration',
    'ceremony',
    'record',
    'registration-options',
    'authentication-options',
    'registration',
    'authentication',
];

const PARTY = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };
const NOW = new Date(1_800_000_000_000);
const USER = { id: Uint8Array.of(1, 2, 3), name: 'ada', displayName: 'Ada' };

afterEach(async () => {
    await useWasm(undefined);
});

/** The vector at `path`, which holds a registration. */
function registration(path: string) {
    const vector = cases().find((one) => one.path === path);
    if (vector === undefined) {
        throw new TypeError(`${path} is no vector`);
    }
    const input = vector.input as Readonly<Record<string, string | number>>;
    return {
        configuration: String(input['configuration']),
        ceremony: Ceremony.fromJson(String(input['ceremony'])),
        response: RegistrationResponse.fromJson(String(input['response'])),
        now: new Date(Number(input['now']) * 1000),
    };
}

/** The kind a registration is refused with, or `taken`. */
async function registered(party: RelyingParty, path: string): Promise<string> {
    const { ceremony, response, now } = registration(path);
    try {
        return (await party.register(ceremony, response, now)).record.toJson();
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : String(error);
    }
}

describe('a relying party handed a module', () => {
    test('asks it for every ceremony of the vectors, and answers what it answers', async () => {
        const module = fake();
        const count = counted(module as unknown as Exports);
        expect(await useWasm(count.module)).toBe(true);
        expect(whyNot()).toBeUndefined();
        const handed = cases().filter((vector) => HANDED.includes(String(vector.input['kind'])));
        expect(handed.length).toBeGreaterThan(100);
        expect(await failures(handed, reaching(count, answer))).toEqual([]);
    });

    test('built of settings, hands over their JSON, which reads as the same settings', async () => {
        const module = fake();
        expect(await useWasm(module)).toBe(true);
        for (const path of [
            'registration/real/py_webauthn/android-key-pixel-8a-status-list.json',
            'registration/real/py_webauthn/android-key-pixel-8a-revoked.json',
        ]) {
            const { configuration } = registration(path);
            const ofSettings = RelyingParty.of(configured(configuration));
            const ofJson = RelyingParty.fromJson(configuration);
            expect(await registered(ofSettings, path)).toBe(await registered(ofJson, path));
            // The second ceremony of a party hands over the JSON written for the first.
            expect(await registered(ofSettings, path)).toBe(await registered(ofJson, path));
        }
        const [first, , second] = module.asked as { configuration: string }[];
        const written = String(first?.configuration);
        expect(written).toContain('"status_list":{"entries":{');
        expect(writtenConfiguration(readConfiguration(written))).toBe(written);
        expect(second?.configuration).toBe(written);
    });

    test('built of JSON in bytes, hands over the text it was built of', async () => {
        const module = fake();
        expect(await useWasm(module)).toBe(true);
        const json = JSON.stringify(PARTY);
        RelyingParty.fromJson(new TextEncoder().encode(json)).beginAuthentication(NOW);
        expect(module.asked).toEqual([
            { configuration: json, now: { milliseconds: NOW.getTime() }, allowed: [] },
        ]);
    });

    test('is judged by it when it is built, and what is kept is read by it', async () => {
        const refusing = (kind: string) => () => {
            throw Object.assign(new Error(`refused: ${kind}`), { kind, detail: {} });
        };
        const ceremony = RelyingParty.of(PARTY).beginAuthentication(NOW).ceremony().toJson();
        const kept = cases().find(
            (vector) => vector.path.startsWith('record/') && 'ok' in (vector.expect as object),
        );
        const record = String(kept?.input['record']);
        const module = {
            ...fake(),
            webauthnConfiguration: refusing('origins'),
            webauthnCeremony: refusing('ceremony'),
            webauthnRecord: refusing('record'),
        };
        // What the package's own code takes is refused, since the module refuses it.
        expect(await useWasm(module)).toBe(true);
        expect(thrown(() => RelyingParty.of(PARTY))).toBe('origins');
        expect(thrown(() => RelyingParty.fromJson(JSON.stringify(PARTY)))).toBe('origins');
        expect(thrown(() => Ceremony.fromJson(ceremony))).toBe('ceremony');
        expect(thrown(() => CredentialRecord.fromJson(record))).toBe('record');
    });

    test('hands over the text bytes hold, and none where they are no UTF-8', async () => {
        const module = fake();
        const asked: string[] = [];
        expect(
            await useWasm({
                ...module,
                webauthnCeremony: (json: string) => {
                    asked.push(json);
                    return module.webauthnCeremony(json);
                },
            }),
        ).toBe(true);
        const written = RelyingParty.of(PARTY).beginAuthentication(NOW).ceremony().toJson();
        expect(Ceremony.fromJson(new TextEncoder().encode(written)).toJson()).toBe(written);
        expect(thrown(() => Ceremony.fromJson(Uint8Array.of(0xff)))).toBe('ceremony');
        expect(asked).toEqual([written, '']);
    });

    test('draws the challenge itself, and hands over none where its random throws', async () => {
        const module = fake();
        expect(await useWasm(module)).toBe(true);
        const party = RelyingParty.of(PARTY);
        const begun = party.beginRegistration(NOW, USER, [], (into) => into.fill(7));
        expect((JSON.parse(begun.options()) as { challenge: string }).challenge).toBe(
            'BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc',
        );
        expect(module.asked[0]).toMatchObject({ user: { id: [1, 2, 3], display_name: 'Ada' } });
        const broken = () => {
            throw new Error('no random');
        };
        expect(thrown(() => party.beginRegistration(NOW, USER, [], broken))).toBe('random');
        expect(thrown(() => party.beginAuthentication(NOW, [], broken))).toBe('random');
        // The user is checked before the random, as the package's own code checks it.
        expect(
            thrown(() =>
                party.beginRegistration(NOW, { ...USER, id: new Uint8Array() }, [], broken),
            ),
        ).toBe('user');
    });

    test('refuses a moment no timestamp holds before it asks', async () => {
        const module = fake();
        expect(await useWasm(module)).toBe(true);
        const party = RelyingParty.of(PARTY);
        const never = new Date(Number.NaN);
        expect(() => party.beginAuthentication(never)).toThrow(
            new RangeError('Invalid Date is no moment a timestamp holds'),
        );
        const ceremony = party.beginAuthentication(NOW).ceremony();
        const response = new AuthenticationResponse(
            Uint8Array.of(1),
            Uint8Array.of(1),
            Uint8Array.of(1),
            Uint8Array.of(1),
        );
        const record = CredentialRecord.fromJson(
            String(
                cases().find(
                    (vector) =>
                        vector.path.startsWith('record/') && 'ok' in (vector.expect as object),
                )?.input['record'],
            ),
        );
        await expect(party.authenticate(ceremony, response, record, never)).rejects.toThrow(
            RangeError,
        );
        expect(module.asked).toHaveLength(1);
    });

    test('reads the module refusals as its own, and passes over what is none of its kinds', async () => {
        const party = RelyingParty.of(PARTY);
        const refusing = (kind: string) => () => {
            throw Object.assign(new Error(`refused: ${kind}`), { kind, detail: {} });
        };
        for (const [kind, expected] of [
            ['challenge', 'challenge'],
            ['request', 'TypeError: refused: request'],
            ['unanswered', 'Error: refused: unanswered'],
        ] as const) {
            const module = {
                ...fake(),
                webauthnBeginAuthentication: refusing(kind),
                webauthnFinishRegistration: refusing(kind),
            };
            expect(await useWasm(module)).toBe(true);
            expect(thrown(() => party.beginAuthentication(NOW))).toBe(expected);
            const { ceremony, response } = registration(
                'registration/real/py_webauthn/android-key-pixel-8a.json',
            );
            const kept = await party.register(ceremony, response, NOW).then(
                () => 'taken',
                (error: unknown) => (error instanceof WebAuthnError ? error.kind : String(error)),
            );
            expect(kept).toBe(expected);
        }
    });

    test('leaves a check with a verifier of the caller own to the package own code', async () => {
        const module = fake();
        expect(await useWasm(module)).toBe(true);
        const path = 'registration/real/py_webauthn/android-key-pixel-8a.json';
        const { configuration, ceremony, response, now } = registration(path);
        const party = RelyingParty.fromJson(configuration);
        const refused = () => Promise.resolve(false);
        await expect(party.register(ceremony, response, now, refused)).rejects.toThrow(
            WebAuthnError,
        );
        expect(module.asked).toHaveLength(0);
    });

    test('hands over what the browser said of the passkey, and nothing where it said nothing', async () => {
        const module = fake();
        expect(await useWasm(module)).toBe(true);
        for (const [path, extensions] of [
            [
                'registration/real/py_webauthn/android-key-pixel-8a.json',
                { credProps: { rk: false } },
            ],
            ['registration/real/py_webauthn/tpm-ecc.json', {}],
        ] as const) {
            const { configuration, ceremony, response, now } = registration(path);
            await RelyingParty.fromJson(configuration)
                .register(ceremony, response, now)
                .catch(() => undefined);
            const { response: handed } = module.asked.at(-1) as { response: string };
            const said = JSON.parse(handed) as { clientExtensionResults: unknown };
            expect(said.clientExtensionResults).toEqual(extensions);
        }
        expect(module.asked).toHaveLength(2);
    });

    test('begins and checks nothing more once its module broke off', async () => {
        const module = fake();
        await useWasm({
            ...module,
            webauthnBeginAuthentication: () => {
                throw Object.assign(new Error('unreachable'), { name: 'RuntimeError' });
            },
        });
        const { configuration, ceremony, response, now } = registration(
            'registration/real/py_webauthn/android-key-pixel-8a.json',
        );
        const party = RelyingParty.fromJson(configuration);
        expect(() => party.beginAuthentication(NOW)).toThrow(Fault);
        expect(() => party.beginRegistration(NOW, USER)).toThrow(Fault);
        await expect(party.register(ceremony, response, now)).rejects.toThrow(Fault);
        expect(module.asked).toEqual([]);
        expect(whyNot()).toContain('the module broke off');
    });

    test('is not handed a module without any one of the functions it asks for', async () => {
        for (const name of [
            'webauthnConfiguration',
            'webauthnCeremony',
            'webauthnRecord',
            'webauthnBeginRegistration',
            'webauthnBeginAuthentication',
            'webauthnFinishRegistration',
            'webauthnFinishAuthentication',
        ]) {
            expect(await useWasm({ ...fake(), [name]: undefined })).toBe(false);
            expect(whyNot()).toBe(
                `the module exports no ${name}: it is not started, or was built without webauthn`,
            );
        }
    });

    test('is not handed a module of another version, and says why', async () => {
        expect(await useWasm(fake('0.0.0-other'))).toBe(false);
        expect(whyNot()).toBe('the module carries webauthn 0.0.0-other, and this package is 0.0.0');
        expect(RelyingParty.of(PARTY).beginAuthentication(NOW).ceremony().isRegistration()).toBe(
            false,
        );
        expect(typeof requireWasm).toBe('function');
    });
});
