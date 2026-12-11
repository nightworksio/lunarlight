// What the attestation vectors do not reach: the readers of each format's structures, byte by
// byte, the roots a relying party is given, and the refusals a certificate or a chain passes on.
import { base64, hex, sha256 } from '@nightworksio/lunarlight-bytes';
import { Document } from '@nightworksio/lunarlight-cbor';
import { PublicKey, der, x509 } from '@nightworksio/lunarlight-crypto';
import { describe, expect, test } from 'vitest';

import {
    readDescription,
    inHardware,
    integers,
    level,
    madeToSign,
    readAuthorizations,
    signs,
} from '../src/android.ts';
import { nonce } from '../src/apple.ts';
import {
    chain,
    checked,
    readAttestationObject,
    readStatement,
    rooted,
    signingAlgorithm,
} from '../src/attestation.ts';
import { MOST_STATEMENTS, RelyingParty, WebAuthnError } from '../src/index.ts';
import { STRENGTH } from '../src/record.ts';
import { type Configuration, built as settingsOf } from '../src/settings.ts';
import { Reader } from '../src/reader.ts';
import {
    TPM_ATTRIBUTES,
    attributes,
    coordinate,
    digest,
    namesTheTpm,
    numbered,
    readAttest,
    readPublic,
    signedOver,
} from '../src/tpm.ts';
import { cborMap, cborText, fromHex } from './make.ts';
import { thrown } from './thrown.ts';

/** `content` written whole under the one-byte tag `tag`. */
function wrapped(tag: number, content: Uint8Array): Uint8Array<ArrayBuffer> {
    return Uint8Array.of(tag, content.length, ...content);
}

/** Section 16.1's root, which every example's chain reaches. */
const ROOT =
    '30820207308201ada003020102021100ed7f905d8bd0b414d1784913170a90b6300a06082a8648ce3d0403023062311e301c06035504030c15576562417574686e207465737420766563746f7273310c300a060355040a0c0357334331253023060355040b0c1c41757468656e74696361746f72204174746573746174696f6e204341310b30090603550406130241413020170d3234303130313030303030305a180f33303234303130313030303030305a3062311e301c06035504030c15576562417574686e207465737420766563746f7273310c300a060355040a0c0357334331253023060355040b0c1c41757468656e74696361746f72204174746573746174696f6e204341310b30090603550406130241413059301306072a8648ce3d020106082a8648ce3d030107034200043269300e5ff7b699015f70cf80a8763bf705bc2e2af0c1b39cff718b7c35880ca30f319078d91b03389a006fdfc8a1dcd84edfa07d30aa13474a248a0dab5baaa3423040300f0603551d130101ff040530030101ff300e0603551d0f0101ff040403020106301d0603551d0e0416041445aff715b0dd786741fee996ebc16547a3931b1e300a06082a8648ce3d04030203480030450220483063b6bb08dcc83da33a02c11d2f42203176893554d138c614a36908724cc8022100f5ef2c912d4500b3e2f5b591d0622491e9f220dfd1f9734ec484bb7e90887663';

const PARTY = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };

describe('a relying party', () => {
    test('is given each format’s roots once, and roots for a format of chains alone', () => {
        const root = x509.Certificate.read(fromHex(ROOT));
        const built = (more: object) => thrown(() => RelyingParty.of({ ...PARTY, ...more }));
        expect(built({ formats: ['none', 'tpm'], roots: { tpm: [root] } })).toBe('taken');
        // A packed statement is asked for as it was made where a root can vouch for its chain.
        const options = RelyingParty.of({ ...PARTY, roots: { packed: [root] } })
            .beginRegistration(new Date(0), { id: Uint8Array.of(1), name: 'a', displayName: '' })
            .options();
        expect(options).toContain('"attestation":"direct"');
        expect(built({ roots: { packed: [] } })).toBe('taken');
        expect(built({ roots: { none: [root] } })).toBe('roots');
        expect(built({ roots: { apple: [root] } })).toBe('roots');
        expect(built({ roots: { packed: [root, root] } })).toBe('roots');
        expect(built({ formats: ['fido-u2f'] })).toBe('roots');
        expect(built({ formats: ['fido-u2f'], unrooted: 'allowed', keystore: 'software' })).toBe(
            'taken',
        );
        expect(built({ formats: ['none', 'none'], roots: { none: [root] } })).toBe('formats');
        // A compound statement's chains are checked to the roots of their own formats, and alone
        // it takes nothing.
        expect(built({ formats: ['packed', 'compound'] })).toBe('taken');
        expect(built({ formats: ['packed', 'compound'], roots: { compound: [root] } })).toBe(
            'roots',
        );
        expect(built({ formats: ['compound'] })).toBe('formats');
        expect(built({ formats: [] })).toBe('formats');
        const json = (roots: unknown) =>
            thrown(() => RelyingParty.fromJson(JSON.stringify({ ...PARTY, roots })));
        expect(json({ packed: [base64(fromHex(ROOT))] })).toBe('taken');
        expect(json({ packed: ['*'] })).toBe('roots');
        expect(json({ packed: [base64(fromHex('3000'))] })).toBe('roots');
        expect(json(null)).toBe('configuration');
        // A list of roots of a format that is none, beside one of a format there is.
        expect(json({ packed: [], tpm2: [] })).toBe('roots');
        expect(built({ roots: { packed: [], tpm2: [] } })).toBe('roots');
        expect(json([])).toBe('configuration');
    });
});

test('the attestation object is a map of its three members alone, each of its type', () => {
    const object = (...pairs: (readonly [string, string])[]) =>
        thrown(() =>
            readAttestationObject(
                Uint8Array.from(
                    cborMap(pairs.map(([name, value]) => [cborText(name), [...fromHex(value)]])),
                ),
            ),
        );
    const fmt = ['fmt', '646e6f6e65'] as const;
    const statement = ['attStmt', 'a0'] as const;
    const data = ['authData', '4100'] as const;
    expect(object(fmt, statement, data)).toBe('taken');
    expect(object(['fmt', '68636f6d706f756e64'], ['attStmt', '80'], data)).toBe('taken');
    for (const pairs of [
        // A member more, in its place in CBOR's order of keys.
        [fmt, ['more', '00'], statement, data],
        [fmt, statement],
        [fmt, data],
        [statement, data],
        [['fmt', '00'], statement, data],
        [fmt, ['attStmt', '80'], data],
        [['fmt', '68636f6d706f756e64'], statement, data],
        [fmt, statement, ['authData', '6100']],
    ] as const) {
        expect(object(...pairs), JSON.stringify(pairs)).toBe('attestation_object');
    }
    for (const written of ['', 'ff', '80', 'a0ff']) {
        expect(
            thrown(() => readAttestationObject(fromHex(written))),
            written,
        ).toBe('attestation_object');
    }
});

describe('a statement', () => {
    test('that is no CBOR is refused before its format is asked', async () => {
        for (const format of ['none', 'compound'] as const) {
            expect(await attested(format, 'ff')).toBe('attestation_statement');
        }
        // A statement of none is an empty map, and nothing else.
        expect(await attested('none', 'a0')).toBe('none');
        expect(await attested('none', '80')).toBe('attestation_statement');
        expect(await attested('none', 'a10102')).toBe('attestation_statement');
    });

    test('of a compound attestation is two to four statements, each of a format allowed', async () => {
        const allowed = { formats: ['none', 'packed', 'compound'] } as const;
        const none = emptyOf('none');
        const list = (count: number, item: string) =>
            (0x80 | count).toString(16) + item.repeat(count);
        for (const count of [2, MOST_STATEMENTS]) {
            expect(await attested('compound', list(count, none), allowed)).toBe('none');
        }
        for (const count of [0, 1, MOST_STATEMENTS + 1]) {
            expect(await attested('compound', list(count, none), allowed)).toBe(
                'attestation_statement',
            );
        }
        for (const [second, kind] of [
            // Not a map, a map of no format, one with a member more, a format that is no text, and
            // a statement that is no map.
            ['a0', 'attestation_statement'],
            ['80', 'attestation_statement'],
            ['a16761747453746d74a0', 'attestation_statement'],
            ['a363666d74646e6f6e656761747453746d74a061780a', 'attestation_statement'],
            ['a263666d74016761747453746d74a0', 'attestation_statement'],
            ['a263666d74646e6f6e656761747453746d7480', 'attestation_statement'],
            // A statement of a format of its own, of none read here, and of one not allowed.
            [emptyOf('compound'), 'attestation_statement'],
            [emptyOf('android-safetynet'), 'unsupported_format'],
            [emptyOf('apple'), 'format_not_allowed'],
            // A statement of none that holds a member.
            ['a263666d74646e6f6e656761747453746d74a163736967f6', 'attestation_statement'],
        ] as const) {
            expect(await attested('compound', `82${none}${second}`, allowed), second).toBe(kind);
        }
        // Each is read and allowed before any is checked.
        const listed = `82a263666d74646e6f6e656761747453746d7480${emptyOf('tpm')}`;
        expect(await attested('compound', listed, allowed)).toBe('attestation_statement');
        const unread = `83a263666d74646e6f6e656761747453746d74a163736967f6${none}${emptyOf('tpm')}`;
        expect(await attested('compound', unread, allowed)).toBe('format_not_allowed');
    });

    test('of a compound attestation vouches for what the most of them did', () => {
        expect(STRENGTH).toEqual(['none', 'self', 'uncertified', 'certified']);
    });

    const every = ['ver', 'alg', 'x5c', 'sig', 'certInfo', 'pubArea'];
    const read = (cbor: string, names: readonly string[] = every) =>
        thrown(() => readStatement(Document.read(fromHex(cbor)).root(), names));

    test('holds its format’s members, each of its type', () => {
        const whole =
            'a663616c67266373696741006376657263322e3063783563824100410167707562' +
            '41726561406863657274496e666f40';
        const statement = readStatement(Document.read(fromHex(whole)).root(), every);
        expect(statement.alg).toBe(-7n);
        expect(statement.ver).toBe('2.0');
        expect([statement.x5c?.own, statement.x5c?.above]).toEqual([
            fromHex('00'),
            [fromHex('01')],
        ]);
        expect([statement.certInfo, statement.pubArea, statement.sig]).toEqual([
            new Uint8Array(),
            new Uint8Array(),
            fromHex('00'),
        ]);
        expect(read(whole, every.slice(0, 5))).toBe('attestation_statement');
        for (const [name, value] of [
            ['63616c67', '4100'],
            ['63736967', '00'],
            ['63766572', '00'],
            ['63783563', '4100'],
            ['6863657274496e666f', '00'],
            ['6770756241726561', '00'],
        ] as const) {
            expect(read(`a1${name}${value}`), name).toBe('attestation_statement');
        }
        expect(read('a1006100')).toBe('attestation_statement');
        expect(read('80')).toBe('attestation_statement');
    });

    test('carries one to ten certificates, each bytes', () => {
        const length = (cbor: string) => {
            const x5c = chain(Document.read(fromHex(cbor)).root());
            return x5c === undefined ? undefined : 1 + x5c.above.length;
        };
        expect(length('8140')).toBe(1);
        expect(length(`8a${'40'.repeat(10)}`)).toBe(10);
        expect(length(`8b${'40'.repeat(11)}`)).toBeUndefined();
        expect(length('80')).toBeUndefined();
        expect(length('8100')).toBeUndefined();
        expect(length('824000')).toBeUndefined();
        expect(length('40')).toBeUndefined();
    });

    test('names an algorithm of its key, and SHA-1 only where a TPM signs', () => {
        const rsa = PublicKey.rsa(new Uint8Array(256).fill(0xc5), Uint8Array.of(1, 0, 1));
        expect(signingAlgorithm(-257n, rsa, false)).toBe('RsaPkcs1Sha256');
        expect(signingAlgorithm(-65535n, rsa, true)).toBe('RsaPkcs1Sha1');
        for (const [alg, sha1] of [
            [-65535n, false],
            [-7n, true],
            [-999n, true],
            [2n ** 63n, true],
        ] as const) {
            expect(thrown(() => signingAlgorithm(alg, rsa, sha1))).toBe('attestation_algorithm');
        }
    });
});

test('a chain that is not one passes its own refusal on', async () => {
    // Past the last day the root holds.
    const now = new Date(Date.UTC(3500, 0, 1));
    const trust = { roots: [], unrooted: 'refused', keystore: 'hardware', now } as const;
    const root = x509.Certificate.read(fromHex(ROOT));
    const refused = await rooted(() => Promise.resolve(true), trust, [root], true).catch(
        (error: unknown) => error,
    );
    expect(refused).toBeInstanceOf(WebAuthnError);
    expect([(refused as WebAuthnError).kind, (refused as WebAuthnError).chain?.kind]).toEqual([
        'chain',
        'out_of_date',
    ]);
    expect((refused as WebAuthnError).certificate).toBeUndefined();
    const unread = new WebAuthnError('certificate', new x509.X509Error('malformed'));
    expect([unread.certificate?.kind, unread.chain, unread.message]).toEqual([
        'malformed',
        undefined,
        'a certificate of the attestation cannot be read: the bytes are not one X.509 certificate in DER',
    ]);
});

describe('a TPM', () => {
    const P256_X = 'afefa16f97ca9b2d23eb86ccb64098d20db90856062eb249c33a9b672f26df61';
    const P256_Y = '930a56b87a2fca66334b03458abf879717c12cc68ed73290af2e2664796b9220';
    const P384_X =
        '4866bd8b01da789e9eb806e5eab05ae5a638542296ab057a2f1bbce9b58f8a08b9171390b58a37ac7fffc2c5f45857da';
    const P384_Y =
        '2a0b024c7f4b72072a1f96bd30a7261aae9571dd39870eb29e55c0941c6b08e89629a1ea1216aa64ce57c2807bf3901a';
    const sized = (content: Uint8Array) =>
        Uint8Array.of(content.length >> 8, content.length & 0xff, ...content);
    const start = (kind: string) => fromHex(`${kind} 000b 00060472 0000 0010`);
    const modulus = new Uint8Array(256).fill(0xc5);
    const rsa = (scheme: string, bits: string, exponent: string) =>
        Uint8Array.of(
            ...start('0001'),
            ...fromHex(scheme),
            ...fromHex(bits),
            ...fromHex(exponent),
            ...sized(modulus),
        );
    const ecc = (scheme: string, curve: string, kdf: string, x: Uint8Array, y: Uint8Array) =>
        Uint8Array.of(
            ...start('0023'),
            ...fromHex(scheme),
            ...fromHex(curve),
            ...fromHex(kdf),
            ...sized(x),
            ...sized(y),
        );

    test('describes an RSA key', () => {
        const key = PublicKey.rsa(modulus, Uint8Array.of(1, 0, 1));
        for (const scheme of ['0010', '0014000b', '0016000c']) {
            const read = readPublic(rsa(scheme, '0800', '00000000'));
            expect(read.key.equals(key)).toBe(true);
            expect([read.nameAlg, read.name]).toEqual([0x000b, 'SHA-256']);
        }
        expect(readPublic(rsa('0010', '0800', '00010001')).key.equals(key)).toBe(true);
        expect(
            readPublic(rsa('0010', '0800', '00000003')).key.equals(
                PublicKey.rsa(modulus, Uint8Array.of(3)),
            ),
        ).toBe(true);
        for (const area of [
            rsa('0010', '07ff', '00000000'),
            rsa('0010', '0400', '00000000'),
            rsa('0018000b', '0800', '00000000'),
            rsa('00140012', '0800', '00000000'),
            Uint8Array.of(...rsa('0010', '0800', '00000000'), 0),
        ]) {
            expect(thrown(() => readPublic(area))).toBe('pub_area');
        }
    });

    test('describes an elliptic curve key', () => {
        const [x, y] = [fromHex(P256_X), fromHex(P256_Y)];
        const key = PublicKey.ec('P-256', Uint8Array.of(4, ...x, ...y));
        for (const scheme of ['0010', '0018000b']) {
            expect(readPublic(ecc(scheme, '0003', '0010', x, y)).key.equals(key)).toBe(true);
        }
        const [x384, y384] = [fromHex(P384_X), fromHex(P384_Y)];
        expect(
            readPublic(ecc('0010', '0004', '0010', x384, y384)).key.equals(
                PublicKey.ec('P-384', Uint8Array.of(4, ...x384, ...y384)),
            ),
        ).toBe(true);
        for (const area of [
            ecc('0010', '0005', '0010', x, y),
            ecc('0010', '0003', '0020', x, y),
            ecc('0014000b', '0003', '0010', x, y),
            ecc('0016000b', '0003', '0010', x, y),
            ecc('00180012', '0003', '0010', x, y),
            ecc('0010', '0003', '0010', Uint8Array.of(0, ...x), y),
        ]) {
            expect(thrown(() => readPublic(area))).toBe('pub_area');
        }
    });

    test('describes no other kind, and nothing cut short', () => {
        const area = rsa('0010', '0800', '00000000');
        for (const [at, byte] of [
            [1, 0x25],
            [3, 0x12],
            [11, 0x06],
        ] as const) {
            const changed = Uint8Array.from(area);
            changed[at] = byte;
            expect(thrown(() => readPublic(changed))).toBe('pub_area');
        }
        for (let cut = 0; cut < area.length; cut += 1) {
            expect(thrown(() => readPublic(area.subarray(0, cut)))).toBe('pub_area');
        }
    });

    test('writes a coordinate at its curve’s length', () => {
        expect(coordinate(Uint8Array.of(1, 2), 'P-256')).toEqual(
            Uint8Array.of(...new Uint8Array(30), 1, 2),
        );
        expect(coordinate(new Uint8Array(48).fill(7), 'P-384')).toEqual(new Uint8Array(48).fill(7));
        expect(coordinate(new Uint8Array(33), 'P-256')).toBeUndefined();
    });

    test('names each hash by its algorithm or its number', async () => {
        expect(signedOver('RsaPkcs1Sha1')).toBe('SHA-1');
        expect(signedOver('EcdsaP256Sha256')).toBe('SHA-256');
        expect(signedOver('RsaPssSha384')).toBe('SHA-384');
        expect(signedOver('RsaPkcs1Sha512')).toBe('SHA-512');
        expect(signedOver('Ed25519')).toBeUndefined();
        expect(signedOver('EcdsaP256Sha384')).toBeUndefined();
        expect([numbered(0x0004), numbered(0x000c), numbered(0x000d), numbered(0x0012)]).toEqual([
            'SHA-1',
            'SHA-384',
            'SHA-512',
            undefined,
        ]);
        const abc = Uint8Array.of(0x61, 0x62, 0x63);
        expect(hex(await digest('SHA-1', abc))).toBe('a9993e364706816aba3e25717850c26c9cd0d89d');
        expect(await digest('SHA-256', abc)).toEqual(sha256(abc));
        expect(hex(await digest('SHA-384', abc)).slice(0, 16)).toBe('cb00753f45a35e8b');
        expect(hex(await digest('SHA-512', abc)).slice(0, 16)).toBe('ddaf35a193617aba');
    });

    test('signs what it attests, named and of this ceremony', () => {
        const attest = (magic: string, kind: string) =>
            Uint8Array.of(
                ...fromHex(magic),
                ...fromHex(kind),
                ...sized(Uint8Array.of(1)),
                ...sized(Uint8Array.of(2)),
                ...new Uint8Array(25),
                ...sized(Uint8Array.of(3)),
                ...sized(Uint8Array.of(4)),
            );
        const info = attest('ff544347', '8017');
        const read = readAttest(info);
        expect([read.extraData, read.name]).toEqual([Uint8Array.of(2), Uint8Array.of(3)]);
        for (const refused of [
            attest('ff544348', '8017'),
            attest('ff544347', '8014'),
            Uint8Array.of(...info, 0),
            ...Array.from({ length: info.length }, (_, cut) => info.subarray(0, cut)),
        ]) {
            expect(thrown(() => readAttest(refused))).toBe('cert_info');
        }
    });

    test('is named by its maker, model and version, however its name is set', () => {
        const [maker, model, version] = TPM_ATTRIBUTES as [Uint8Array, Uint8Array, Uint8Array];
        const pair = (oid: Uint8Array) =>
            wrapped(
                0x30,
                Uint8Array.of(...wrapped(0x06, oid), ...wrapped(0x0c, Uint8Array.of(0x78))),
            );
        const directory = (sets: readonly (readonly Uint8Array[])[]) =>
            wrapped(
                0xa4,
                wrapped(
                    0x30,
                    Uint8Array.of(
                        ...sets.flatMap((set) => [
                            ...wrapped(
                                0x31,
                                Uint8Array.of(...set.flatMap((oid) => [...pair(oid)])),
                            ),
                        ]),
                    ),
                ),
            );
        const names = (...parts: Uint8Array[]) =>
            wrapped(0x30, Uint8Array.of(...parts.flatMap((part) => [...part])));
        const together = directory([[maker, model, version]]);
        const dns = fromHex('820361 2e62');
        expect(namesTheTpm(names(together))).toBe(true);
        expect(namesTheTpm(names(directory([[version], [model], [maker]])))).toBe(true);
        expect(namesTheTpm(names(dns, together))).toBe(true);
        expect(namesTheTpm(names(directory([[maker, version]])))).toBe(false);
        expect(namesTheTpm(names(dns))).toBe(false);
        expect(namesTheTpm(together)).toBe(false);
        expect(namesTheTpm(names(fromHex('a4020500')))).toBe(false);
        expect(namesTheTpm(names(fromHex('a400')))).toBe(false);
        expect(namesTheTpm(names(together, fromHex('05')))).toBe(false);
        expect(namesTheTpm(names(together, fromHex('a4020500')))).toBe(false);
        expect(attributes(fromHex('0500'))).toBeUndefined();
        const name = (content: string) => wrapped(0x30, fromHex(content));
        expect(attributes(name('310830060601020c0178'))).toEqual([Uint8Array.of(2)]);
        expect(attributes(name('3000'))).toBeUndefined();
        expect(attributes(name('3105300306012a'))).toBeUndefined();
        expect(attributes(name('310b30090601020c01780500'))).toBeUndefined();
        expect(attributes(name('3103310100'))).toBeUndefined();
    });

    test('reads no further than its bytes, and refuses each read that runs out', () => {
        const reader = new Reader(Uint8Array.of(9, 1, 2, 3, 4, 5, 6, 7, 0, 1, 8, 7), 'pub_area');
        expect([reader.byte(), reader.u16(), reader.u32()]).toEqual([9, 0x0102, 0x03040506]);
        expect([reader.take(0), reader.left()]).toEqual([
            new Uint8Array(),
            Uint8Array.of(7, 0, 1, 8, 7),
        ]);
        expect(reader.take(1)).toEqual(Uint8Array.of(7));
        expect(reader.sized()).toEqual(Uint8Array.of(8));
        expect(
            thrown(() => {
                reader.end();
            }),
        ).toBe('pub_area');
        expect(reader.take(1)).toEqual(Uint8Array.of(7));
        expect(
            thrown(() => {
                reader.end();
            }),
        ).toBe('taken');
        // A read past the end is refused, whatever the buffer holds beyond the bytes read.
        const within = Uint8Array.of(0xff, 1, 2, 3, 0xff).subarray(1, 4);
        for (const read of [
            (from: Reader) => from.take(4),
            (from: Reader) => from.u32(),
            (from: Reader) => [from.u16(), from.u16()],
            (from: Reader) => [from.take(3), from.byte()],
            (from: Reader) => from.sized(),
        ]) {
            expect(thrown(() => read(new Reader(within, 'cert_info')))).toBe('cert_info');
        }
        expect(new Reader(within, 'cert_info').take(3)).toEqual(Uint8Array.of(1, 2, 3));
        expect(new Reader(Uint8Array.of(0, 1, 2), 'cert_info').sized()).toEqual(Uint8Array.of(2));
    });
});

describe('an Android key', () => {
    const SIGNS = 'a1053103020102bf853e03020100';
    const list = (fields: string) => wrapped(0x30, fromHex(fields));
    const described = (levels: readonly [number, number], software: string, hardware: string) =>
        wrapped(
            0x30,
            Uint8Array.of(
                ...fromHex('0202012c'),
                0x0a,
                0x01,
                levels[0],
                ...fromHex('0202012c'),
                0x0a,
                0x01,
                levels[1],
                ...wrapped(0x04, Uint8Array.of(9)),
                0x04,
                0x00,
                ...list(software),
                ...list(hardware),
            ),
        );

    test('is described as kept where it is and made to sign', () => {
        const value = described([1, 2], '', SIGNS);
        const description = readDescription(value);
        expect([description?.attested, description?.kept, description?.challenge]).toEqual([
            1,
            2,
            Uint8Array.of(9),
        ]);
        const later = Uint8Array.of(...value, 0x02, 0x01, 0x01);
        later[1] = (later[1] ?? 0) + 3;
        expect(readDescription(later)).toBeDefined();
        for (let cut = 0; cut < value.length; cut += 1) {
            expect(readDescription(value.subarray(0, cut))).toBeUndefined();
        }
        expect(readDescription(described([3, 1], '', SIGNS))).toBeUndefined();
        expect(readDescription(described([1, 1], '05', SIGNS))).toBeUndefined();
        const kept = fromHex('3005 0202012c 0a');
        expect(readDescription(kept)).toBeUndefined();
        // Each field is read in its place: neither version, nor the key's unique id, is passed over.
        const fields = (whole: Uint8Array<ArrayBuffer>) => {
            const read = new der.Reader(der.whole(whole, der.SEQUENCE));
            return Array.from({ length: 8 }, () => read.any()?.encoded ?? new Uint8Array());
        };
        const all = fields(value);
        for (const left of [0, 2, 5]) {
            const without = all.filter((_, at) => at !== left).flatMap((field) => [...field]);
            const read = readDescription(wrapped(0x30, Uint8Array.from(without)));
            expect(read, String(left)).toBeUndefined();
        }
    });

    test('is in hardware where both levels and the hardware’s list say so', () => {
        const read = (levels: readonly [number, number], software: string, hardware: string) => {
            const description = readDescription(described(levels, software, hardware));
            return description === undefined
                ? undefined
                : [madeToSign(description), inHardware(description)];
        };
        expect(read([1, 1], '', SIGNS)).toEqual([true, true]);
        expect(read([0, 1], '', SIGNS)).toEqual([true, false]);
        expect(read([1, 0], '', SIGNS)).toEqual([true, false]);
        expect(read([1, 1], SIGNS, '')).toEqual([true, false]);
        expect(read([1, 1], 'a1053103020102', 'bf853e03020100')).toEqual([true, false]);
        expect(read([1, 1], 'bf853e03020100', 'a1053103020102')).toEqual([true, false]);
        expect(read([1, 1], SIGNS, 'bf853e03020102')).toEqual([false, false]);
        expect(read([1, 1], 'a1053103020103', SIGNS)).toEqual([false, true]);
        expect(read([1, 1], '', 'a1053103020102')).toEqual([false, false]);
        expect(read([1, 1], '', 'bf853e03020100')).toEqual([false, false]);
        expect(read([1, 1], '', 'a1083106020102020103bf853e03020100')).toEqual([false, false]);
        // An origin and a purpose are each one byte.
        expect(read([1, 1], '', 'a1053103020102bf853e0402020000')).toEqual([false, false]);
        expect(read([1, 1], '', 'a10631040202 0200 bf853e03020100')).toEqual([false, false]);
    });

    test('lists each field read here once', () => {
        const read = (fields: string) => readAuthorizations(fromHex(fields))?.allApplications;
        expect(read('')).toBe(false);
        expect(read(SIGNS)).toBe(false);
        expect(read('bf84580205000302ff')).toBeUndefined();
        expect(read('bf8458020500')).toBe(true);
        expect(read('a203020101bf8458020500')).toBe(true);
        // A field not read here may be given twice.
        expect(read('a203020103a203020103')).toBe(false);
        for (const fields of [
            'a1053103020102a1053103020102',
            'bf8458020500bf8458020500',
            'bf853e03020100bf853e03020100',
            '3000',
            '8100',
            'bf8458020101',
            'bf853e020500',
            'a1023000',
            'a1',
        ]) {
            expect(read(fields), fields).toBeUndefined();
        }
        expect(readAuthorizations(undefined)).toBeUndefined();
        expect(integers(fromHex('3106020102020103'))).toEqual([Uint8Array.of(2), Uint8Array.of(3)]);
        expect(integers(fromHex('3100'))).toEqual([]);
        expect(integers(fromHex('3003020102'))).toBeUndefined();
        expect(integers(fromHex('31020500'))).toBeUndefined();
        expect(integers(fromHex('310302010200'))).toBeUndefined();
        expect(signs([Uint8Array.of(2)])).toBe(true);
        expect(signs([Uint8Array.of(2), Uint8Array.of(3)])).toBe(false);
        expect(signs([])).toBe(false);
        expect(signs([Uint8Array.of(2, 0)])).toBe(false);
        expect([level(Uint8Array.of(0)), level(Uint8Array.of(2))]).toEqual([0, 2]);
        expect([level(Uint8Array.of(3)), level(Uint8Array.of(0, 1)), level(undefined)]).toEqual([
            undefined,
            undefined,
            undefined,
        ]);
    });
});

test('Apple’s nonce is the one octet string inside tag one', () => {
    const value = new Uint8Array(32).fill(7);
    const named = (head: string, more = '') =>
        nonce(Uint8Array.of(...fromHex(head), ...value, ...fromHex(more)));
    expect(named('3024a1220420')).toEqual(value);
    expect(named('30220420')).toBeUndefined();
    expect(named('3024a2220420')).toBeUndefined();
    expect(named('3026a1220420', '0500')).toBeUndefined();
    expect(named('a1220420')).toBeUndefined();
    expect(named('3024a1220421', '00')).toBeUndefined();
});

/** `{"fmt": <name>, "attStmt": {}}`, in CBOR's hex, for a name shorter than 24 bytes. */
function emptyOf(name: string): string {
    return `a263666d74${(0x60 | name.length).toString(16)}${hex(new TextEncoder().encode(name))}6761747453746d74a0`;
}

/**
 * What checking the statement `cbor` of `format` answers, for a relying party with `more` in its
 * configuration: the attestation, or the kind it is refused with.
 */
async function attested(
    format: 'none' | 'compound',
    cbor: string,
    more: Partial<Configuration> = {},
): Promise<string> {
    try {
        return await checked(
            () => Promise.resolve(true),
            format,
            fromHex(cbor),
            {} as Parameters<typeof checked>[3],
            settingsOf({ ...PARTY, ...more }),
            new Date(1_800_000_000_000),
        );
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : 'thrown';
    }
}
