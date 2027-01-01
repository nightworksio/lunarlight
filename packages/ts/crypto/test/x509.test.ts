import { type Bytes, same, utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    BIT_STRING,
    BOOLEAN,
    GENERALIZED_TIME,
    INTEGER,
    NULL,
    OCTET_STRING,
    OID,
    SEQUENCE,
    SET,
    UTC_TIME,
    UTF8_STRING,
    explicit,
    write,
} from '../src/der.ts';
import { CryptoError, JwsError, PublicKey, x509 } from '../src/index.ts';
import { dotted } from '../src/x509/fields.ts';
import {
    AUTHORITY,
    COMMON_NAME,
    ED25519,
    P256,
    certificate,
    fake,
    handed,
    key,
    name,
    oid,
    verify,
} from './certificates.ts';

const { Certificate, ChainError, Check, X509Error } = x509;

const MOMENT = new Date('2027-01-15T08:00:00Z');
const ROOT = Certificate.read(certificate('Root', key(1), 'Root', key(1), [AUTHORITY]));

test('a key certified by an authority the root signed reads back to it, and its signatures reach the verifier', async () => {
    const authority = Certificate.read(certificate('Authority', P256, 'Root', key(1), [AUTHORITY]));
    const own = Certificate.read(certificate('leaf.example', key(3), 'Authority', P256));
    await new Check([ROOT], MOMENT).verify(verify, [own, authority]);
    // The root signed last, with Ed25519, and the authority before it with ECDSA, which reaches
    // the verifier as `r` and `s` at the length of the curve.
    expect(handed.last?.algorithm).toBe('Ed25519');
    const check = new Check([ROOT], MOMENT);
    await check.verify(verify, [own, authority, ROOT]);
    handed.last = undefined;
    await expect(check.verify(verify, [own])).rejects.toThrow(ChainError);
    expect(handed.last).toBeUndefined();
    await check.verify(
        async (...asked) => {
            const answer = await verify(...asked);
            if (asked[0] === 'EcdsaP256Sha256') {
                expect(asked[3]).toHaveLength(64);
            }
            return answer;
        },
        [own, authority],
    );
});

test("a verifier that refuses the key, or a signature that is not the key's, signs nothing", async () => {
    const own = Certificate.read(certificate('leaf.example', key(3), 'Root', key(1)));
    const check = new Check([ROOT], MOMENT);
    await check.verify(verify, [own, ROOT]);
    const refusing = (): Promise<boolean> => Promise.reject(new TypeError('refused'));
    await expect(check.verify(refusing, [own, ROOT])).rejects.toMatchObject({ kind: 'unsigned' });
    const forged = Certificate.read(certificate('leaf.example', key(3), 'Root', key(2)));
    await expect(check.verify(verify, [forged, ROOT])).rejects.toMatchObject({
        kind: 'unsigned',
    });
    await expect(check.verify(verify, [forged])).rejects.toMatchObject({ kind: 'no_root' });
});

test('an algorithm the verifier does not check is said to be that', async () => {
    const own = Certificate.read(certificate('leaf.example', key(3), 'Root', key(1)));
    const check = new Check([ROOT], MOMENT);
    const unsupported = (): Promise<boolean> =>
        Promise.reject(new CryptoError('unsupported', undefined, 'Ed25519'));
    const refused = { kind: 'unsupported_algorithm' };
    await expect(check.verify(unsupported, [own])).rejects.toMatchObject(refused);
    await expect(check.verify(unsupported, [own, ROOT])).rejects.toMatchObject(refused);
    // A root of the same name that did not sign it says nothing against it.
    const other = Certificate.read(certificate('Root', key(4), 'Root', key(4), [AUTHORITY]));
    const among = new Check([ROOT, other], MOMENT);
    let asked = 0;
    const once = (): Promise<boolean> => {
        asked += 1;
        return asked === 1 ? unsupported() : Promise.resolve(false);
    };
    await expect(among.verify(once, [own])).rejects.toMatchObject(refused);
    // A chain to no root given is that, whatever is checked.
    const stranger = Certificate.read(certificate('leaf.example', key(3), 'Other', key(1)));
    await expect(check.verify(unsupported, [stranger])).rejects.toMatchObject({ kind: 'no_root' });
});

test('a check made into another leaves the one it was made from as it was', async () => {
    const own = Certificate.read(certificate('leaf.example', key(3), 'Root', key(1)));
    const check = new Check([ROOT], MOMENT);
    const narrow = check.accepting(['EcdsaP256Sha256']);
    await expect(narrow.verify(verify, [own])).rejects.toMatchObject({ kind: 'no_root' });
    await expect(narrow.verify(verify, [own, ROOT])).rejects.toMatchObject({
        kind: 'unaccepted_algorithm',
    });
    await check.verify(verify, [own, ROOT]);
    const late = new Check([ROOT], new Date('2040-01-01T00:00:00Z'));
    await expect(late.verify(verify, [own])).rejects.toMatchObject({ kind: 'out_of_date' });
    // The root is held to its dates as well, unless they are set aside too.
    await expect(late.ignoringTheKeysDates().verify(verify, [own])).rejects.toMatchObject({
        kind: 'root_out_of_date',
    });
    const lenient = late.ignoringTheKeysDates().ignoringTheRootsDates();
    await expect(lenient.verify(verify, [own])).resolves.toBeUndefined();
    const either = late.ignoringTheRootsDates().ignoringTheKeysDates().accepting(['Ed25519']);
    await expect(either.verify(verify, [own])).resolves.toBeUndefined();
    await expect(late.ignoringTheRootsDates().verify(verify, [own])).rejects.toMatchObject({
        kind: 'out_of_date',
    });
    await expect(narrow.ignoringTheRootsDates().verify(verify, [own, ROOT])).rejects.toMatchObject({
        kind: 'unaccepted_algorithm',
    });
    const unending = late.ignoringExpiry().ignoringTheRootsDates();
    await expect(unending.verify(verify, [own])).resolves.toBeUndefined();
    await expect(late.ignoringExpiry().verify(verify, [own])).rejects.toMatchObject({
        kind: 'root_out_of_date',
    });
    const early = new Check([ROOT], new Date('2000-01-01T00:00:00Z'));
    await expect(early.ignoringExpiry().verify(verify, [own])).rejects.toMatchObject({
        kind: 'out_of_date',
    });
    expect(x509.ACCEPTED).not.toContain('RsaPkcs1Sha1');
    expect(x509.ACCEPTED).toHaveLength(11);
});

test('a certificate holds from the first second of its dates through the last', () => {
    const own = Certificate.read(certificate('leaf.example', key(3), 'Root', key(1)));
    const [first, last] = [own.notBefore() * 1000, own.notAfter() * 1000];
    expect(own.holdsAt(new Date(first))).toBe(true);
    expect(own.holdsAt(new Date(first - 1))).toBe(false);
    expect(own.holdsAt(new Date(last + 999))).toBe(true);
    expect(own.holdsAt(new Date(last + 1000))).toBe(false);
    expect(own.holdsAt(new Date(Number.NaN))).toBe(false);
});

test('a name gives the text of an attribute by its type, and every attribute as it is written', () => {
    const own = Certificate.read(certificate('leaf.example', key(3), '', key(1)));
    const subject = own.subject();
    expect(subject.text(COMMON_NAME)).toBe('leaf.example');
    expect(subject.text('2.5.4.10')).toBeUndefined();
    expect(subject.isEmpty()).toBe(false);
    expect(own.issuer().isEmpty()).toBe(true);
    const [attribute] = subject.attributes();
    expect(attribute?.oid()).toBe(COMMON_NAME);
    expect(attribute?.tag()).toBe(UTF8_STRING);
    expect(attribute?.value()).toEqual(utf8('leaf.example'));
    expect(same(subject.der(), name('leaf.example'))).toBe(true);
    expect(String(own)).toBe('Certificate { subject: leaf.example, issuer: - }');
});

test('what a certificate hands out is a copy, and so is what it was read from', () => {
    const der = certificate('leaf.example', key(3), 'Root', key(1), [AUTHORITY]);
    const own = Certificate.read(der);
    der.fill(0);
    own.der().fill(0);
    own.serial().fill(0);
    own.subject().der().fill(0);
    own.subject().attributes()[0]?.value().fill(0);
    own.extensions()[0]?.value().fill(0);
    expect(own.der()[0]).toBe(0x30);
    expect(own.serial()).toEqual(Uint8Array.of(1));
    expect(own.subject().text(COMMON_NAME)).toBe('leaf.example');
    expect(own.extension('2.5.29.19')?.value()[0]).toBe(0x30);
    expect(own.extension('2.5.29.15')).toBeUndefined();
    expect(own.signedWith(key(9))).toBe('Ed25519');
    expect(own.signedWith(P256)).toBeUndefined();
});

test('every refusal has a name and says what it is', () => {
    const certificates: readonly [x509.X509Reason, string][] = [
        ['too_large', 'the certificate is larger than a certificate is read from'],
        ['malformed', 'the bytes are not one X.509 certificate in DER'],
        ['unreadable_key', "the certificate's key is not one that is read here"],
        [
            'negative_serial',
            "the certificate's serial number is negative, which a strict reading refuses",
        ],
        [
            'null_parameters',
            'the certificate names ECDSA with a NULL parameter, which a strict reading refuses',
        ],
        [
            'unreadable_name',
            "one of the certificate's alternative names is not written as its kind is",
        ],
        [
            'unreadable_constraints',
            "the certificate's name constraints are not written as RFC 5280 writes them",
        ],
        [
            'unreadable_list',
            'the bytes are not one certificate revocation list in DER that is read here',
        ],
    ];
    for (const [kind, message] of certificates) {
        const error = new X509Error(kind);
        expect([error.name, error.kind, error.message]).toEqual(['X509Error', kind, message]);
        expect(error.said.id).toBe(`crypto.certificate.${kind}`);
    }
    const chains: readonly [x509.ChainReason, string][] = [
        ['empty', 'the chain holds no certificate'],
        ['too_long', 'the chain holds more certificates than a chain is read with'],
        [
            'critical_extension',
            'a certificate of the chain marks critical an extension that is not understood',
        ],
        ['out_of_date', 'a certificate of the chain does not hold at this moment'],
        ['unlinked', 'a certificate of the chain is not issued by the next one'],
        [
            'not_an_authority',
            'a certificate of the chain signed another without being an authority that may',
        ],
        ['path_too_long', 'an authority of the chain signed below more authorities than it allows'],
        [
            'unaccepted_algorithm',
            'a certificate of the chain is signed under an algorithm that is not accepted',
        ],
        [
            'unsupported_algorithm',
            'a certificate of the chain is signed under an algorithm that is not checked here',
        ],
        ['unsigned', 'a certificate of the chain is not signed by its issuer'],
        ['no_root', 'the chain does not end in a certificate one of the roots signed'],
        [
            'unreadable_constraints',
            'the name constraints of an authority of the chain are not ones that are read here',
        ],
        [
            'uncompared_name',
            "a certificate of the chain bears a name that cannot be held to its authority's name constraints",
        ],
        [
            'outside_constraints',
            'a certificate of the chain bears a name its authority may not vouch for',
        ],
        ['revoked', 'a certificate of the chain is one its issuer has taken back'],
        [
            'revocation_unknown',
            'no revocation list answers for a certificate of the chain at this moment',
        ],
    ];
    for (const [kind, message] of chains) {
        const error = new ChainError(kind);
        expect([error.name, error.kind, error.message]).toEqual(['ChainError', kind, message]);
        expect(error.said.id).toBe(`crypto.chain.${kind}`);
        const token = new JwsError(error);
        expect([token.kind, token.chain]).toEqual([kind, error]);
        expect(token.message).toBe(`the token's certificates do not vouch for its key: ${message}`);
        expect(JSON.parse(JSON.stringify(token.said))).toEqual({
            id: 'crypto.jws.chain',
            arguments: { reason: { id: `crypto.chain.${kind}`, arguments: {} } },
        });
    }
    expect(new JwsError('malformed').chain).toBeUndefined();
});

/** What reading a certificate of the serial number `serial`, as it is written, answers. */
function serialRead(serial: Bytes, reading?: x509.Reading): string {
    try {
        const read = Certificate.read(
            certificate('own', key(7), 'Root', key(1), [], serial),
            reading,
        );
        return (
            (read.negativeSerial() ? '-' : '') +
            Array.from(read.serial(), (byte) => byte.toString(16).padStart(2, '0')).join('')
        );
    } catch (error) {
        return error instanceof X509Error ? error.kind : 'thrown';
    }
}

test('a negative serial number is read by its magnitude unless it is read strictly', () => {
    const cases: readonly [readonly number[], string][] = [
        [[0xff], '-01'],
        [[0xff, 0x01], '-ff'],
        [[0x80], '-80'],
        [[0xff, 0x7f], '-81'],
        [[0xfe, 0x00], '-0200'],
        [[0x80, 0x00, 0x00], '-800000'],
        [[0x80, ...new Array<number>(19).fill(0)], `-80${'00'.repeat(19)}`],
    ];
    for (const [written, answer] of cases) {
        expect(serialRead(Uint8Array.from(written))).toBe(answer);
        expect(serialRead(Uint8Array.from(written), 'lenient')).toBe(answer);
        expect(serialRead(Uint8Array.from(written), 'strict')).toBe('negative_serial');
    }
    expect(serialRead(Uint8Array.of(0x01), 'strict')).toBe('01');
    expect(serialRead(Uint8Array.of(0x00, 0x80), 'strict')).toBe('80');
    for (const written of [
        [0x80, ...new Array<number>(20).fill(0)],
        [0x01, ...new Array<number>(20).fill(0)],
        [],
        [0x00],
        [0x00, 0x01],
        [0xff, 0x80],
    ]) {
        expect(serialRead(Uint8Array.from(written))).toBe('malformed');
        expect(serialRead(Uint8Array.from(written), 'strict')).toBe('malformed');
    }
});

test('ECDSA named with a NULL is read unless it is read strictly, and nothing else in its place', () => {
    const read = (named: Bytes, reading?: x509.Reading, serial?: Bytes): string => {
        try {
            const der = certificate('own', key(7), 'Root', P256, [], serial, named);
            return Certificate.read(der, reading).signedWith(P256) ?? 'none';
        } catch (error) {
            return error instanceof X509Error ? error.kind : 'thrown';
        }
    };
    for (const [dotted, algorithm] of [
        ['1.2.840.10045.4.3.2', 'EcdsaP256Sha256'],
        ['1.2.840.10045.4.3.3', 'EcdsaP256Sha384'],
    ] as const) {
        const nulled = write(SEQUENCE, oid(dotted), write(NULL));
        expect(read(nulled)).toBe(algorithm);
        expect(read(nulled, 'strict')).toBe('null_parameters');
        expect(read(write(SEQUENCE, oid(dotted)), 'strict')).toBe(algorithm);
        for (const named of [
            write(SEQUENCE, oid(dotted), write(NULL, Uint8Array.of(0))),
            write(SEQUENCE, oid(dotted), write(NULL), write(NULL)),
            write(SEQUENCE, oid(dotted), write(OCTET_STRING)),
        ]) {
            expect(read(named)).toBe('malformed');
            expect(read(named, 'strict')).toBe('malformed');
        }
    }
    // Ed25519 takes no parameter, and a negative serial number is asked of before the algorithm.
    expect(read(write(SEQUENCE, oid('1.3.101.112'), write(NULL)))).toBe('malformed');
    const nulled = write(SEQUENCE, oid('1.2.840.10045.4.3.2'), write(NULL));
    expect(read(nulled, 'strict', Uint8Array.of(0xff))).toBe('negative_serial');
    expect(read(write(SEQUENCE, write(NULL)))).toBe('malformed');
});

test('a basic constraint written as its default is refused however a certificate is read', () => {
    const written = write(
        SEQUENCE,
        oid('2.5.29.19'),
        write(OCTET_STRING, write(SEQUENCE, write(BOOLEAN, Uint8Array.of(0)))),
    );
    const der = certificate('own', key(7), 'Root', key(1), [written]);
    for (const reading of ['lenient', 'strict'] as const) {
        expect(() => Certificate.read(der, reading)).toThrow(new X509Error('malformed'));
    }
});

/** What reading `der` answers: its version, or the kind of its refusal. */
function readOf(der: Bytes): number | string {
    try {
        return Certificate.read(der).version();
    } catch (error) {
        return error instanceof X509Error ? error.kind : 'thrown';
    }
}

/** A certificate of `parts` signed by key 1, in place of what `certificate` writes. */
function written(...parts: readonly Bytes[]): Bytes {
    const tbs = write(SEQUENCE, ...parts);
    return write(SEQUENCE, tbs, ED25519, write(BIT_STRING, Uint8Array.of(0), fake(key(1), tbs)));
}

/** The parts of a certificate past its version, of the validity `from` to `until`. */
function after(from: Bytes, until: Bytes): readonly Bytes[] {
    return [
        write(INTEGER, Uint8Array.of(1)),
        ED25519,
        name('Root'),
        write(SEQUENCE, from, until),
        name('own'),
        key(7).toSpki(),
    ];
}

const FROM = write(UTC_TIME, utf8('250101000000Z'));
const UNTIL = write(UTC_TIME, utf8('350101000000Z'));

test('a version is left out as 1 or written as 3, in its one spelling, before a serial number', () => {
    const version = (...content: number[]): Bytes =>
        write(explicit(0), write(INTEGER, Uint8Array.from(content)));
    expect(readOf(written(...after(FROM, UNTIL)))).toBe(1);
    expect(readOf(written(version(2), ...after(FROM, UNTIL)))).toBe(3);
    for (const wrong of [
        version(0),
        version(1),
        version(2, 0),
        version(0, 2),
        write(explicit(0), write(OCTET_STRING, Uint8Array.of(2))),
        write(explicit(0)),
    ]) {
        expect(readOf(written(wrong, ...after(FROM, UNTIL)))).toBe('malformed');
    }
    // A serial number is an `INTEGER`, and nothing else in its place.
    const [, ...rest] = after(FROM, UNTIL);
    expect(readOf(written(write(OCTET_STRING, Uint8Array.of(1)), ...rest))).toBe('malformed');
});

test('a time is its digits and a Z, of a day its month has', () => {
    const at = (tag: number, text: string): Bytes => write(tag, utf8(text));
    const time = (from: Bytes): number | string => readOf(written(...after(from, UNTIL)));
    expect(time(at(UTC_TIME, '250101000000Z'))).toBe(1);
    expect(time(at(GENERALIZED_TIME, '20250101000000Z'))).toBe(1);
    // A leap year's February has a 29th, and its other months none of a day more.
    expect(time(at(UTC_TIME, '280229000000Z'))).toBe(1);
    expect(time(at(GENERALIZED_TIME, '20000229000000Z'))).toBe(1);
    for (const wrong of [
        at(UTC_TIME, '2501010000000'),
        at(UTC_TIME, '250101000000z'),
        at(UTC_TIME, '250101000000'),
        at(UTC_TIME, '20250101000000Z'),
        at(GENERALIZED_TIME, '250101000000Z'),
        at(UTC_TIME, '280431000000Z'),
        at(UTC_TIME, '270229000000Z'),
        at(GENERALIZED_TIME, '21000229000000Z'),
        // A digit before the time or a character after it.
        at(UTC_TIME, '0250101000000Z'),
        at(UTC_TIME, '250101000000Z0'),
        at(GENERALIZED_TIME, '020250101000000Z'),
        at(GENERALIZED_TIME, '20250101000000Z0'),
        // A digit more after the seconds, where each field before it is of a time.
        at(UTC_TIME, '2501010000000Z'),
        at(GENERALIZED_TIME, '202501010000000Z'),
        write(UTC_TIME, Uint8Array.of(0xff, ...utf8('50101000000Z'))),
        write(UTF8_STRING, utf8('250101000000Z')),
    ]) {
        expect(time(wrong)).toBe('malformed');
    }
});

test('an object identifier is read in its fewest bytes, of arcs within 64 bits', () => {
    const named = (...content: number[]): string => {
        try {
            const der = certificate(
                'own',
                key(7),
                'Root',
                key(1),
                [],
                Uint8Array.of(1),
                write(SEQUENCE, write(OID, Uint8Array.from(content))),
            );
            return Certificate.read(der).signedWith(key(9)) ?? 'none';
        } catch (error) {
            return error instanceof X509Error ? error.kind : 'thrown';
        }
    };
    // `1.3.101.112`, Ed25519's, in its one spelling and in one with a byte to spare.
    expect(named(0x2b, 0x65, 0x70)).toBe('Ed25519');
    expect(named(0x80, 0x2b, 0x65, 0x70)).toBe('malformed');
    expect(named(0x2b, 0x80, 0x65, 0x70)).toBe('malformed');
    expect(named(0x2b, 0x65, 0x70, 0x80)).toBe('malformed');
    expect(named()).toBe('malformed');
    const of = (content: readonly number[]): string | undefined => dotted(Uint8Array.from(content));
    // A byte of 80 within an arc is one of its digits.
    expect(of([0x2b, 0x81, 0x80, 0x01])).toBe('1.3.16385');
    // The most an arc holds, and one more.
    expect(of([0x2b, 0x81, ...new Array<number>(8).fill(0xff), 0x7f])).toBe(
        `1.3.${2n ** 64n - 1n}`,
    );
    expect(of([0x2b, 0x82, ...new Array<number>(8).fill(0x80), 0x00])).toBeUndefined();
    // The first two arcs are written as one.
    expect([0x27, 0x28, 0x4f, 0x50].map((first) => of([first]))).toEqual([
        '0.39',
        '1.0',
        '1.39',
        '2.0',
    ]);
    expect(of([0x81, 0x00])).toBe('2.48');
});

test('an extension of each type read here, or that holds nothing asked of, may be marked critical', () => {
    const critical = (type: string): Bytes =>
        write(
            SEQUENCE,
            oid(type),
            write(BOOLEAN, Uint8Array.of(0xff)),
            write(OCTET_STRING, write(SEQUENCE, write(OID, Uint8Array.of(0x2b)))),
        );
    const understood = (type: string): boolean =>
        Certificate.read(certificate('own', key(7), 'Root', key(1), [critical(type)])).understood();
    for (const type of [
        '2.5.29.37',
        '2.5.29.17',
        '2.5.29.30',
        '2.5.29.32',
        '2.5.29.14',
        '2.5.29.35',
    ]) {
        expect([type, understood(type)]).toEqual([type, true]);
    }
    expect(understood('2.5.29.18')).toBe(false);
});

test('an extension or a list of purposes that is no SEQUENCE is refused', () => {
    const read = (extension: Bytes): string => {
        try {
            const der = certificate('own', key(7), 'Root', key(1), [extension]);
            return String(Certificate.read(der).purposes());
        } catch (error) {
            return error instanceof X509Error ? error.kind : 'thrown';
        }
    };
    const purposes = (value: Bytes): Bytes =>
        write(SEQUENCE, oid('2.5.29.37'), write(OCTET_STRING, value));
    expect(read(purposes(write(SEQUENCE, oid('1.3.6.1.5.5.7.3.1'))))).toBe('1.3.6.1.5.5.7.3.1');
    expect(read(purposes(write(SET, oid('1.3.6.1.5.5.7.3.1'))))).toBe('malformed');
    expect(read(write(SET, oid('2.5.29.18'), write(OCTET_STRING)))).toBe('malformed');
});

test('a certificate signed under ML-DSA names the parameter set of the key that signs it', () => {
    for (const [last, kind, length, algorithm] of [
        [17, 'ml_dsa_44', 1312, 'MlDsa44'],
        [18, 'ml_dsa_65', 1952, 'MlDsa65'],
        [19, 'ml_dsa_87', 2592, 'MlDsa87'],
    ] as const) {
        const named = write(SEQUENCE, oid(`2.16.840.1.101.3.4.3.${String(last)}`));
        const own = Certificate.read(
            certificate('own', key(7), 'Root', key(1), [], Uint8Array.of(1), named),
        );
        expect(own.signedWith(PublicKey.mlDsa(kind, new Uint8Array(length)))).toBe(algorithm);
        expect(own.signedWith(key(9))).toBeUndefined();
    }
});
