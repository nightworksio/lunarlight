// A module required: the package's own code never answers in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { expect, test } from 'vitest';

import {
    Ceremony,
    CredentialRecord,
    ModuleRequired,
    RegistrationResponse,
    RelyingParty,
    WebAuthnError,
    requireWasm,
    useWasm,
} from '../src/index.ts';
import { cases } from './cases.ts';
import { fake } from './fake.ts';

const PARTY = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };
const NOW = new Date(1_800_000_000_000);

/** A registration of the vectors that is taken. */
function registration() {
    const input = cases().find(
        (vector) => vector.path === 'registration/real/py_webauthn/android-key-pixel-8a.json',
    )?.input as Readonly<Record<string, string | number>>;
    return {
        party: RelyingParty.fromJson(String(input['configuration'])),
        ceremony: Ceremony.fromJson(String(input['ceremony'])),
        response: RegistrationResponse.fromJson(String(input['response'])),
        now: new Date(Number(input['now']) * 1000),
    };
}

test('a module that is refused where one is required is thrown at, and so is every ceremony', async () => {
    // What is built and read before a module is required is held, and asks for nothing by itself.
    const party = RelyingParty.of(PARTY);
    const { party: registering, ceremony, response, now } = registration();
    await expect(requireWasm(fake('0.0.0-other'))).rejects.toThrow(ModuleRequired);
    expect(() => party.beginAuthentication(NOW)).toThrow(
        'the module is required for webauthn, and the module carries webauthn 0.0.0-other, and this package is 0.0.0',
    );
    expect(() => RelyingParty.of(PARTY)).toThrow(ModuleRequired);
    expect(() => RelyingParty.fromJson(JSON.stringify(PARTY))).toThrow(ModuleRequired);
    expect(() => Ceremony.fromJson(ceremony.toJson())).toThrow(ModuleRequired);
    expect(() => CredentialRecord.fromJson('{}')).toThrow(ModuleRequired);
    await expect(registering.register(ceremony, response, now)).rejects.toThrow(ModuleRequired);
});

test('a module that is taken answers every ceremony, and no verifier of the caller own is', async () => {
    const module = fake();
    expect(await useWasm(module, { required: true })).toBe(true);
    const { party, ceremony, response, now } = registration();
    const taken = await party.register(ceremony, response, now);
    expect(taken.userVerified).toBe(true);
    expect(module.asked).toHaveLength(1);
    await expect(
        party.register(ceremony, response, now, () => Promise.resolve(true)),
    ).rejects.toThrow('a module that is required checks every signature with its own verifier');
    await expect(useWasm(fake('0.0.0-other'), { required: true })).rejects.toThrow(ModuleRequired);
});

test('the requirement stays where no module is given after', async () => {
    expect(await useWasm(undefined)).toBe(false);
    const thrown = (() => {
        try {
            RelyingParty.of(PARTY).beginAuthentication(NOW);
            return undefined;
        } catch (error) {
            return error;
        }
    })();
    expect(thrown).toBeInstanceOf(ModuleRequired);
    expect(thrown).not.toBeInstanceOf(WebAuthnError);
    expect((thrown as ModuleRequired).kind).toBe('module_required');
});
