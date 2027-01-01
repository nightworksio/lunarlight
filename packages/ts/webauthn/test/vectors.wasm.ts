// Every ceremony of the vectors, begun and checked through the wasm module, each reaching it rather
// than this package's own code; and a module that does not match refused, the package's own code
// answering in its place.
import { expect, test } from 'vitest';

import { built, counted, passing, reaching, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import {
    Ceremony,
    RegistrationResponse,
    RelyingParty,
    WebAuthnError,
    useWasm,
    whyNot,
} from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';
import { configured } from './fake.ts';

const module = await built('webauthn');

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

test('every ceremony of the vectors is answered through the module, and each reaches it', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    const handed = cases().filter((vector) => HANDED.includes(String(vector.input['kind'])));
    expect(handed.length).toBeGreaterThan(100);
    expect(await failures(handed, reaching(count, answer))).toEqual([]);
});

test('a relying party built of settings hands the module what one built of JSON does', async () => {
    expect(await useWasm(module)).toBe(true);
    for (const path of [
        'registration/real/py_webauthn/android-key-pixel-8a-status-list.json',
        'registration/real/py_webauthn/android-key-pixel-8a-revoked.json',
        'registration/real/py_webauthn/tpm-ecc.json',
        'registration/model/of-its-aaguid.json',
        'registration/model/reported-revoked.json',
    ]) {
        const input = cases().find((vector) => vector.path === path)?.input ?? {};
        const configuration = String(input['configuration']);
        const ceremony = Ceremony.fromJson(String(input['ceremony']));
        const response = RegistrationResponse.fromJson(String(input['response']));
        const now = new Date(Number(input['now']) * 1000);
        const kinds = await Promise.all(
            [RelyingParty.of(configured(configuration)), RelyingParty.fromJson(configuration)].map(
                (party) =>
                    party.register(ceremony, response, now).then(
                        (taken) => taken.record.toJson(),
                        (error: unknown) =>
                            error instanceof WebAuthnError ? error.kind : String(error),
                    ),
            ),
        );
        expect(kinds[0]).toBe(kinds[1]);
    }
});

test('a module that does not match is refused, and the own code answers instead', async () => {
    const handed = cases().filter((vector) => HANDED.includes(String(vector.input['kind'])));
    for (const refused of [
        versioned(module, '0.0.0-other'),
        without(module, 'webauthnFinishAuthentication'),
    ]) {
        const count = counted(refused);
        expect(await useWasm(count.module)).toBe(false);
        expect(whyNot()).toBeDefined();
        expect(await failures(handed.slice(0, 20), passing(count, answer))).toEqual([]);
    }
});
