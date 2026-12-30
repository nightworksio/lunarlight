// App Attest as the Rust crate checks it: Apple's sample attestation taken and refused by the
// first check it fails, the shapes read before anything is checked, assertions counted, and a
// check and a key refused where they could not hold.
import { sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { Document } from '@nightworksio/lunarlight-cbor';
import { fromBase64url, x509 } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import { readAssertion, statement } from '../src/appAttest.ts';
import { isAppId } from '../src/appKey.ts';
import { AuthenticatorData } from '../src/authData.ts';
import {
    APP_ATTESTATION_ROOT,
    AppAttest,
    AppKey,
    ENVIRONMENTS,
    MOST_APP_ID_BYTES,
    MOST_CONFIGURATION_BYTES,
    MOST_RECORD_BYTES,
    WebAuthnError,
} from '../src/index.ts';
import { ROOT, cborBytes, cborMap, cborText, fromHex, input } from './make.ts';
import { thrown } from './thrown.ts';

/** The App ID of Apple's sample. */
const APP = '1234567890.com.example.myapp';

/** The bytes the member `name` of `fields` writes in base64url. */
function bytes(fields: Readonly<Record<string, unknown>>, name: string): Uint8Array<ArrayBuffer> {
    return fromBase64url(String(fields[name])) ?? new Uint8Array();
}

/** A moment in seconds. */
function at(seconds: number): Date {
    return new Date(seconds * 1000);
}

/** The bytes `written` writes in hex. */
function hex(written: string): Uint8Array<ArrayBuffer> {
    return fromHex(written);
}

/** The kind `promise` rejects with, or `taken` where it fulfils. */
async function rejected(promise: Promise<unknown>): Promise<string> {
    try {
        await promise;
        return 'taken';
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : String(error);
    }
}

const SAMPLE = input('app-attest/attestation/apple-sample');
const ASSERTED = input('app-attest/assertion/first');

/** Apple's sample checked by `check`, with `keyId` and `hash`, at `seconds`. */
function sample(
    check: AppAttest,
    keyId: Uint8Array = bytes(SAMPLE, 'key_id'),
    hash: Uint8Array = utf8('example_server_challenge'),
    seconds = 1_776_800_000,
) {
    return check.attest(keyId, bytes(SAMPLE, 'attestation'), hash, at(seconds));
}

test('Apple’s sample is taken and answers its key', async () => {
    const attested = await sample(AppAttest.of({ appIds: [APP] }));
    expect(attested.key.keyId).toEqual(bytes(SAMPLE, 'key_id'));
    expect([attested.key.appId, attested.key.environment, attested.key.counter]).toEqual([
        APP,
        'production',
        0,
    ]);
    expect(attested.receipt).toHaveLength(3977);
    expect([attested.validationCategory, attested.bundleVersion]).toEqual([1, '1']);
    expect(AppKey.fromJson(attested.key.toJson())).toEqual(attested.key);
});

test('a key nobody named is the one its certificate is for', async () => {
    const check = AppAttest.of({ appIds: [APP] });
    const object = bytes(SAMPLE, 'attestation');
    const now = at(1_776_800_000);
    const unnamed = await check.attest(undefined, object, utf8('example_server_challenge'), now);
    expect(unnamed).toEqual(await sample(check));
    expect(unnamed.key.keyId).toEqual(bytes(SAMPLE, 'key_id'));
    // Every other check is made all the same.
    expect(await rejected(check.attest(undefined, object, utf8('another'), now))).toBe('nonce');
});

test('Apple’s sample is refused by the first check it fails', async () => {
    const check = AppAttest.of({ appIds: [APP] });
    const id = bytes(SAMPLE, 'key_id');
    expect(await rejected(sample(check, id, undefined, 1_777_000_000))).toBe('chain');
    const elsewhere = AppAttest.of({
        appIds: [APP],
        roots: [x509.Certificate.read(fromHex(ROOT))],
    });
    expect(await rejected(sample(elsewhere))).toBe('no_root');
    expect(await rejected(sample(check, id, utf8('another')))).toBe('nonce');
    expect(await rejected(sample(check, id.subarray(0, 31)))).toBe('key_id');
    const other = AppAttest.of({ appIds: ['ABCDE12345.org.example.other'] });
    expect(await rejected(sample(other))).toBe('rp_id_hash');
    // The key is the one its id names before its app is asked.
    expect(await rejected(sample(other, id.subarray(0, 31)))).toBe('key_id');
    const developing = AppAttest.of({ appIds: [APP], environments: ['development'] });
    expect(await rejected(sample(developing))).toBe('environment');
    const either = AppAttest.of({
        appIds: ['ABCDE12345.org.example.other', APP],
        environments: ['development', 'production'],
    });
    expect((await sample(either)).key.appId).toBe(APP);
});

/** The authenticator data of Apple's sample, which attests its key. */
function sampleData(): Uint8Array {
    const pairs = Document.read(bytes(SAMPLE, 'attestation')).root().map()?.pairs() ?? [];
    const [, data] = pairs.find(([name]) => name.text() === 'authData') ?? [];
    return Uint8Array.from(data?.bytes() ?? []);
}

test('a credential certificate that names no nonce is refused as no nonce', async () => {
    // A chain to its own root that is no Apple one, so its first certificate has no nonce in it.
    const made = input('android-attest/attestation/made/taken-with-the-root');
    const [own, above, root] = (made['chain'] as unknown[]).map((one) =>
        Uint8Array.from(fromBase64url(String(one)) ?? []),
    );
    const chain = [own, above].map((one) => cborBytes(one ?? new Uint8Array()));
    const object = cborMap([
        [cborText('fmt'), cborText('apple-appattest')],
        [
            cborText('attStmt'),
            cborMap([
                [cborText('x5c'), [0x82, ...chain.flat()]],
                [cborText('receipt'), cborBytes(new Uint8Array())],
            ]),
        ],
        [cborText('authData'), cborBytes(sampleData())],
    ]);
    const check = AppAttest.of({
        appIds: [APP],
        roots: [x509.Certificate.read(root ?? new Uint8Array())],
    });
    const now = new Date(Number(made['now']) * 1000);
    expect(
        await rejected(
            check.attest(new Uint8Array(32), Uint8Array.from(object), new Uint8Array(), now),
        ),
    ).toBe('nonce');
});

test('an attestation is an App Attest object with a chain and a receipt', async () => {
    const check = AppAttest.of({ appIds: [APP] });
    const attest = (object: Uint8Array) =>
        rejected(check.attest(new Uint8Array(32), object, new Uint8Array(), at(1_776_800_000)));
    expect(await attest(hex('80'))).toBe('attestation_object');
    // {"fmt": "packed", "attStmt": {}, "authData": h''}
    const packed = 'a363666d74667061636b65646761747453746d74a068617574684461746140';
    expect(await attest(hex(packed))).toBe('unsupported_format');
    // {"fmt": "apple-appattest", "attStmt": <statement>, "authData": h''}
    const object = (written: string) =>
        hex(
            `a363666d746f6170706c652d6170706174746573746761747453746d74${written}68617574684461746140`,
        );
    expect(await attest(object('a0'))).toBe('attestation_statement');
    // {"x5c": [h'00'], "receipt": h''}: read whole, then the data is short.
    expect(await attest(object('a263783563814100677265636569707440'))).toBe('authenticator_data');
    // {"x5c": [h'00'], "receipt": h'ff'}
    const [x5c, receipt] = statement(hex('a263783563814100677265636569707441ff'));
    expect([x5c.own, x5c.above, receipt]).toEqual([Uint8Array.of(0), [], Uint8Array.of(0xff)]);
    for (const refused of [
        // No x5c, no receipt, an empty chain, a receipt of text, a certificate of text, a member
        // besides them, and a list.
        'a1677265636569707440',
        'a163783563814100',
        'a26378356380677265636569707440',
        'a26378356381410067726563656970746161',
        'a263783563816161677265636569707440',
        'a3637369674063783563814100677265636569707440',
        '80',
    ]) {
        expect(
            thrown(() => statement(hex(refused))),
            refused,
        ).toBe('attestation_statement');
    }
});

test('an assertion is a map of its signature and its data alone', () => {
    // {"signature": h'01', "authenticatorData": h'02'}
    const both = 'a2697369676e617475726541017161757468656e74696361746f72446174614102';
    expect(readAssertion(hex(both))).toEqual([Uint8Array.of(1), Uint8Array.of(2)]);
    for (const refused of [
        // A signature alone, the data alone, a signature of text, a member besides them, a list,
        // and nothing.
        'a1697369676e61747572654101',
        'a17161757468656e74696361746f72446174614102',
        'a2697369676e617475726561017161757468656e74696361746f72446174614102',
        'a3617840697369676e617475726541017161757468656e74696361746f72446174614102',
        '8241014102',
        '',
    ]) {
        expect(
            thrown(() => readAssertion(hex(refused))),
            refused,
        ).toBe('assertion');
    }
});

test('an assertion counts up and holds to the key’s app and environment', async () => {
    const check = AppAttest.fromJson(String(ASSERTED['configuration']));
    const key = AppKey.fromJson(String(ASSERTED['key']));
    const assertion = bytes(ASSERTED, 'assertion');
    const hash = bytes(ASSERTED, 'client_data_hash');
    const asserted = await check.assert(key, assertion, hash);
    expect([asserted.key.counter, asserted.validationCategory, asserted.bundleVersion]).toEqual([
        1,
        undefined,
        undefined,
    ]);
    // The key as the assertion left it takes it no more.
    expect(await rejected(check.assert(asserted.key, assertion, hash))).toBe('counter');
    expect(await rejected(check.assert(key, assertion, utf8('another request')))).toBe('signature');
    const other = AppAttest.of({ appIds: ['ABCDE12345.org.example.other'], roots: check.roots() });
    expect(await rejected(other.assert(key, assertion, hash))).toBe('rp_id_hash');
    const developing = AppAttest.of({ appIds: [key.appId], environments: ['development'] });
    expect(await rejected(developing.assert(key, assertion, hash))).toBe('environment');
});

test('the extensions say how the app was launched where they say', async () => {
    // The data of the vectors' first assertion, its extensions written after it without their flag.
    const check = AppAttest.fromJson(String(ASSERTED['configuration']));
    const key = AppKey.fromJson(String(ASSERTED['key']));
    const [, authData] = readAssertion(bytes(ASSERTED, 'assertion'));
    const read = AuthenticatorData.readUnflagged(authData);
    expect(read.extensions).toBeUndefined();
    // {"apple_bundle_version_01": "2.1", "apple_validation_category_01": h'04000000'}
    const both =
        'a2776170706c655f62756e646c655f76657273696f6e5f303163322e31' +
        '781c6170706c655f76616c69646174696f6e5f63617465676f72795f30314404000000';
    const extended = AuthenticatorData.readUnflagged(Uint8Array.from([...authData, ...hex(both)]));
    expect(extended.extensions).toEqual(hex(both));
    // The signature is over the data as written, so a key that is no longer counted is refused
    // first by the signature, which shows the extensions were read before it.
    for (const refused of [
        // The category a number, of three bytes, the version bytes, a list, and a map cut short.
        'a1781c6170706c655f76616c69646174696f6e5f63617465676f72795f303104',
        'a1781c6170706c655f76616c69646174696f6e5f63617465676f72795f303143040000',
        'a1776170706c655f62756e646c655f76657273696f6e5f30314131',
        '80',
        'a1',
    ]) {
        const assertion = written(bytes(ASSERTED, 'assertion'), hex(refused));
        expect(await rejected(check.assert(key, assertion, new Uint8Array())), refused).toBe(
            'authenticator_data',
        );
    }
    // Data that attests a key is an attestation's, never an assertion's.
    const attesting = asserting(Uint8Array.of(1), sampleData());
    expect(await rejected(check.assert(key, attesting, new Uint8Array()))).toBe(
        'authenticator_data',
    );
    // {"other": 1}: passed over, so the signature is what refuses it.
    const passed = written(bytes(ASSERTED, 'assertion'), hex('a1656f7468657201'));
    expect(await rejected(check.assert(key, passed, new Uint8Array()))).toBe('signature');
});

/**
 * The assertion `assertion` with `extensions` written after its data: a map of its signature and
 * its data, the signature first, as CBOR's canonical order sorts them.
 */
function written(assertion: Uint8Array<ArrayBuffer>, extensions: Uint8Array): Uint8Array {
    const [signature, authData] = readAssertion(assertion);
    return asserting(signature, Uint8Array.from([...authData, ...extensions]));
}

/** An assertion of `signature` and `data`, the signature first, as CBOR's canonical order sorts them. */
function asserting(signature: Uint8Array, data: Uint8Array): Uint8Array {
    return Uint8Array.from(
        cborMap([
            [cborText('signature'), cborBytes(signature)],
            [cborText('authenticatorData'), cborBytes(data)],
        ]),
    );
}

test('a check is built where its configuration holds', () => {
    const check = AppAttest.of({ appIds: [APP] });
    expect([check.appIds(), check.environments()]).toEqual([[APP], ['production']]);
    expect(check.roots().map((root) => root.der())).toEqual([
        x509.Certificate.read(fromBase64(APP_ATTESTATION_ROOT) ?? new Uint8Array()).der(),
    ]);
    expect(AppAttest.fromJson(`{"app_ids":["${APP}"]}`).appIds()).toEqual([APP]);
    expect(AppAttest.fromJson(utf8(`{"app_ids":["${APP}"]}`)).appIds()).toEqual([APP]);
    const built = (configuration: Parameters<typeof AppAttest.of>[0]) =>
        thrown(() => AppAttest.of(configuration));
    expect(built({ appIds: [APP, APP] })).toBe('app_id');
    expect(built({ appIds: ['app'] })).toBe('app_id');
    expect(built({ appIds: [] })).toBe('app_id');
    expect(built({ appIds: [APP], environments: [] })).toBe('configuration');
    expect(built({ appIds: [APP], environments: ['development', 'development'] })).toBe(
        'configuration',
    );
    const root = x509.Certificate.read(fromHex(ROOT));
    expect(built({ appIds: [APP], roots: [] })).toBe('roots');
    expect(built({ appIds: [APP], roots: [root, root] })).toBe('roots');
    expect(AppAttest.of({ appIds: [APP], roots: [root] }).roots()).toEqual([root]);
    // A caller in JavaScript may hand over anything.
    const loose = (value: unknown) => built(value as Parameters<typeof AppAttest.of>[0]);
    expect(loose({ appIds: 'app' })).toBe('configuration');
    expect(loose({ appIds: [1] })).toBe('configuration');
    expect(loose({ appIds: [APP], environments: ['staging'] })).toBe('configuration');
    expect(loose({ appIds: [APP], roots: ['MIIB'] })).toBe('configuration');
    const json = (written: string) => thrown(() => AppAttest.fromJson(written));
    expect(json(`{"app_ids":["${'a'.repeat(MOST_CONFIGURATION_BYTES)}"]}`)).toBe('configuration');
    // A configuration of the most bytes is read, and one a byte longer is not.
    const longest = `{"app_ids":["${APP}"]}`.padEnd(MOST_CONFIGURATION_BYTES, ' ');
    expect(AppAttest.fromJson(longest).appIds()).toEqual([APP]);
    expect(json(`${longest} `)).toBe('configuration');
    const both = AppAttest.fromJson(
        `{"app_ids":["${APP}"],"environments":["development","production"]}`,
    );
    expect(both.environments()).toEqual(['development', 'production']);
    expect(json(`{"app_ids":["${APP}"],"roots":["AAAA"]}`)).toBe('roots');
    expect(json(`{"app_ids":["${APP}"],"roots":["A"]}`)).toBe('roots');
    expect(json(`{"app_ids":["${APP}"],"more":1}`)).toBe('configuration');
});

test('an App ID is a Team ID, a dot and a bundle ID', () => {
    for (const appId of [
        APP,
        'ABCDE12345.a',
        'ABCDE12345.com.example.app-test',
        '0123456789.A-b.9',
        `ABCDE12345.${'a'.repeat(MOST_APP_ID_BYTES - 11)}`,
    ]) {
        expect(isAppId(appId), appId).toBe(true);
    }
    for (const appId of [
        '',
        'ABCDE12345',
        'ABCDE12345.',
        'ABCDE1234.com.example',
        'ABCDE123456.com.example',
        'abcde12345.com.example',
        'ABCDE-2345.com.example',
        'ABCDE12345.com..example',
        'ABCDE12345..com',
        'ABCDE12345.com.',
        'ABCDE12345.com.exa_mple',
        'ABCDE12345.com.exa mple',
        'ABCDE12345.com.éxample',
        `ABCDE12345.${'a'.repeat(MOST_APP_ID_BYTES - 10)}`,
    ]) {
        expect(isAppId(appId), appId).toBe(false);
    }
});

test('a key is written and read back as itself', () => {
    const written = String(ASSERTED['key']);
    const key = AppKey.fromJson(written);
    expect(key.toJson()).toBe(written);
    expect(key.counted(7).counter).toBe(7);
    expect(key.keyId).toEqual(sha256(key.point));
    expect(ENVIRONMENTS).toEqual(['production', 'development']);
    const long = `{"note":"${'a'.repeat(MOST_RECORD_BYTES)}",${written.slice(1)}`;
    expect(thrown(() => AppKey.fromJson(long))).toBe('app_key');
    expect(thrown(() => AppKey.fromJson(utf8(written)))).toBe('taken');
});
