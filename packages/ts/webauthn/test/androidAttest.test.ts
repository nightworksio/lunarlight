// Android's key attestation as the Rust crate checks it: a made key taken and answered, a check
// refused where it could not hold, an app's package name read as Android writes one, and the app a
// key's description names read whole.
import { utf8 } from '@nightworksio/lunarlight-bytes';
import { base64url, fromBase64url, x509 } from '@nightworksio/lunarlight-crypto';
import { base64url, fromBase64, fromBase64url, hex } from '@nightworksio/lunarlight-encoding';
import { sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { readApplication, versionCode } from '../src/androidAttest.ts';
import {
    ANDROID_ATTESTATION_ROOTS,
    type AndroidApp,
    AndroidAttest,
    MOST_CONFIGURATION_BYTES,
    SECURITY_LEVELS,
    StatusList,
    WebAuthnError,
} from '../src/index.ts';
import { fromHex, input } from './make.ts';
import { thrown } from './thrown.ts';

/** The SHA-256 of the made app's signing certificate, as its vectors hold it. */
const SIGNER = 'gTpcK3EMMRNeQNLkXRZKX44sFrKwoCQyVX4bG3ELMK0';

/** The bytes the base64url `written` holds. */
function bytes(written: unknown): Uint8Array<ArrayBuffer> {
    return fromBase64url(String(written)) ?? new Uint8Array();
}

/** The app of the made vectors. */
const APP: AndroidApp = { package: 'com.example.app', signatures: [bytes(SIGNER)] };

/** The made vectors' root. */
function madeRoot(): x509.Certificate {
    const chain = input('android-attest/attestation/made/taken-with-the-root')['chain'];
    return x509.Certificate.read(bytes((chain as unknown[])[2]));
}

/** The vector at `path` checked by `check`. */
async function attested(check: AndroidAttest, path: string) {
    const vector = input(`android-attest/${path}`);
    const chain = (vector['chain'] as unknown[]).map(bytes);
    const now = new Date(Number(vector['now']) * 1000);
    return check.attest(chain, bytes(vector['challenge']), now);
}

test('a made key is taken and answered', async () => {
    const check = AndroidAttest.of({ apps: [APP], roots: [madeRoot()] });
    const taken = await attested(check, 'attestation/made/taken');
    expect([taken.package, taken.version, taken.securityLevel]).toEqual([
        'com.example.app',
        42n,
        'trusted_environment',
    ]);
    const expected = input('android-attest/attestation/made/taken');
    const chain = expected['chain'] as unknown[];
    const own = x509.Certificate.read(bytes(chain[0]));
    expect(taken.key.toSpki()).toEqual(own.key().toSpki());
});

test('a chain of more certificates than a chain holds is refused before it is read', async () => {
    const check = AndroidAttest.of({ apps: [APP], roots: [madeRoot()] });
    const vector = input('android-attest/attestation/made/taken');
    const [own] = (vector['chain'] as unknown[]).map(bytes);
    const chained = async (length: number) => {
        const chain = Array.from({ length }, () => own ?? new Uint8Array());
        try {
            await check.attest(chain, new Uint8Array(), new Date(0));
            return 'taken';
        } catch (error) {
            return error instanceof WebAuthnError ? (error.chain?.kind ?? error.kind) : 'thrown';
        }
    };
    expect(await chained(x509.MOST_CHAIN + 1)).toBe('too_long');
    expect(await chained(x509.MOST_CHAIN)).toBe('key_description');
});

test('an unlocked or unverified phone is taken only where the check says so', async () => {
    const roots = [madeRoot()];
    const strict = AndroidAttest.of({ apps: [APP], roots });
    const trusting = AndroidAttest.of({
        apps: [APP],
        roots,
        trustUnlockedOrUnverifiedDevices: true,
    });
    const software = AndroidAttest.of({ apps: [APP], roots, securityLevel: 'software' });
    for (const path of [
        'attestation/made/unlocked',
        'attestation/made/booted-unverified',
        'attestation/made/no-root-of-trust',
    ]) {
        await expect(attested(strict, path), path).rejects.toMatchObject({
            kind: 'root_of_trust',
        });
        expect((await attested(trusting, path)).package, path).toBe('com.example.app');
        expect((await attested(software, path)).package, path).toBe('com.example.app');
    }
});

test('a check is built where its configuration holds', () => {
    const check = AndroidAttest.of({ apps: [APP] });
    expect(check.apps()).toEqual([APP]);
    expect(check.securityLevel()).toBe('trusted_environment');
    expect(check.trustsUnlockedOrUnverifiedDevices()).toBe(false);
    const google = ANDROID_ATTESTATION_ROOTS.map((written) =>
        x509.Certificate.read(fromBase64(written) ?? new Uint8Array()),
    );
    expect(check.roots().map((root) => root.der())).toEqual(google.map((root) => root.der()));
    // The SHA-256 of each, as its documentation notes it.
    expect(google.map((root) => hex(sha256(root.der())))).toEqual([
        'cedb1cb6dc896ae5ec797348bce9286753c2b38ee71ce0fbe34a9a1248800dfc',
        '6d9db4ce6c5c0b293166d08986e05774a8776ceb525d9e4329520de12ba4bcc0',
        '186b2e7eeb8d5b6a644fb6cf26d03ffed25c803da1fb7791d798dac390c4ae28',
    ]);
    expect(check.statusList()).toBeUndefined();
    const json = AndroidAttest.fromJson(
        `{"apps":[{"package":"com.example.app","signatures":["${SIGNER}"]}]}`,
    );
    expect(json.apps()).toEqual([APP]);
    const bytes = AndroidAttest.fromJson(
        utf8(`{"apps":[{"package":"com.example.app","signatures":["${SIGNER}"]}]}`),
    );
    expect(bytes.apps()).toEqual([APP]);
    const listed = StatusList.read(utf8('{"entries":{"2a5":{}}}'));
    const strict = AndroidAttest.of({
        apps: [APP],
        securityLevel: 'strong_box',
        trustUnlockedOrUnverifiedDevices: true,
        roots: [madeRoot()],
        statusList: listed,
    });
    expect([strict.securityLevel(), strict.roots().length, strict.statusList()]).toEqual([
        'strong_box',
        1,
        listed,
    ]);
    expect(strict.trustsUnlockedOrUnverifiedDevices()).toBe(true);
    const trusting = AndroidAttest.fromJson(
        `{"apps":[{"package":"com.example.app","signatures":["${SIGNER}"]}],"trust_unlocked_or_unverified_devices":true}`,
    );
    expect(trusting.trustsUnlockedOrUnverifiedDevices()).toBe(true);
    // A configuration of the most bytes is read, and one a byte longer is not.
    const written = `{"apps":[{"package":"com.example.app","signatures":["${SIGNER}"]}]}`;
    const longest = written.padEnd(MOST_CONFIGURATION_BYTES, ' ');
    expect(AndroidAttest.fromJson(longest).apps()).toEqual([APP]);
    expect(thrown(() => AndroidAttest.fromJson(`${longest} `))).toBe('configuration');
});

test('a check that could not hold is refused', () => {
    const built = (configuration: unknown) =>
        thrown(() => AndroidAttest.of(configuration as Parameters<typeof AndroidAttest.of>[0]));
    expect(built({ apps: [] })).toBe('android_apps');
    expect(built({ apps: [APP, APP] })).toBe('android_apps');
    expect(built({ apps: [{ package: 'com.example.other', signatures: [] }] })).toBe(
        'android_apps',
    );
    expect(built({ apps: [{ package: 'com.example', signatures: [new Uint8Array(31)] }] })).toBe(
        'android_apps',
    );
    // Every app and every signature holds, not one of them alone.
    const short = { package: 'com.example', signatures: [new Uint8Array(32), new Uint8Array(31)] };
    expect(built({ apps: [short] })).toBe('android_apps');
    const unnamed = { package: 'android', signatures: [new Uint8Array(32)] };
    expect(built({ apps: [APP, unnamed] })).toBe('android_apps');
    // A signature of JSON is read as the app is, before the members after the apps.
    const json = (...signatures: string[]) =>
        thrown(() =>
            AndroidAttest.fromJson(
                `{"apps":[{"package":"com.example.app","signatures":${JSON.stringify(signatures)}}],"security_level":"tee"}`,
            ),
        );
    expect(json(SIGNER, base64url(new Uint8Array(31)))).toBe('android_apps');
    expect(json(SIGNER)).toBe('configuration');
    expect(built({ apps: [APP], roots: [] })).toBe('roots');
    expect(built({ apps: [APP], roots: [madeRoot(), madeRoot()] })).toBe('roots');
    expect(built({ apps: APP })).toBe('configuration');
    expect(built({ apps: [{ package: 1, signatures: [] }] })).toBe('configuration');
    expect(built({ apps: [null] })).toBe('configuration');
    expect(built({ apps: [{ package: 'com.example', signatures: ['a'] }] })).toBe('configuration');
    expect(built({ apps: [APP], securityLevel: 'tee' })).toBe('configuration');
    expect(built({ apps: [APP], trustUnlockedOrUnverifiedDevices: 'yes' })).toBe('configuration');
    expect(built({ apps: [APP], roots: ['a root'] })).toBe('configuration');
    expect(built({ apps: [APP], statusList: {} })).toBe('configuration');
});

test("an app's package name is written as Android writes one", () => {
    const signatures = [new Uint8Array(32)];
    const named = (written: string) =>
        thrown(() => AndroidAttest.of({ apps: [{ package: written, signatures }] }));
    for (const taken of ['com.example.app', 'a.b', 'Com.Example9.App_1', 'org.example_2.app']) {
        expect(named(taken), taken).toBe('taken');
    }
    for (const refused of [
        '',
        'android',
        'com.',
        '.com',
        'com..app',
        'com.2app',
        'com._app',
        'com.exa-mple',
        'com.exämple',
    ]) {
        expect(named(refused), refused).toBe('android_apps');
    }
});

test('a security level is named and ordered', () => {
    expect(SECURITY_LEVELS).toEqual(['software', 'trusted_environment', 'strong_box']);
});

test("a version code is one to eight bytes in two's complement", () => {
    expect(versionCode(undefined)).toBeUndefined();
    expect(versionCode(new Uint8Array())).toBeUndefined();
    expect(versionCode(new Uint8Array(9))).toBeUndefined();
    expect(versionCode(Uint8Array.of(42))).toBe(42n);
    expect(versionCode(Uint8Array.of(0xff))).toBe(-1n);
    expect(versionCode(Uint8Array.of(0x00, 0x80))).toBe(128n);
    expect(versionCode(new Uint8Array(8).fill(0x80))).toBe(-0x7f7f_7f7f_7f7f_7f80n);
    expect(versionCode(Uint8Array.of(0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff))).toBe(
        0x7fff_ffff_ffff_ffffn,
    );
});

test('an app named by a key is read whole', () => {
    // OCTET STRING { SEQUENCE { SET { SEQUENCE { "a.b", 3 } }, SET { h'01' } } }
    const named = readApplication(fromHex('04133011310a30080403612e620201033103040101'));
    expect(named?.packages).toEqual([[utf8('a.b'), 3n]]);
    expect(named?.digests).toEqual([Uint8Array.of(1)]);
    for (const refused of [
        // Not in an OCTET STRING, a SET in place of the SEQUENCE, a field after the sets, a
        // package with a field after its version, a digest that is a number, and no digests.
        '3011310a30080403612e620201033103040101',
        '040e300c310a30080403612e62020103',
        '04133111310a30080403612e620201033103040101',
        '04163014310a30080403612e620201033103040101020100',
        '04163014310d300b0403612e620201030201003103040101',
        '04133011310a30080403612e620201033103020101',
    ]) {
        expect(readApplication(fromHex(refused)), refused).toBeUndefined();
    }
});
