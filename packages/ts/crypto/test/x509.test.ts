import { type Bytes, joined, same, sha256, utf8 } from '@nightworksio/lunarlight-bytes';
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
import { signatureToDer } from '../src/ecdsa.ts';
import { type Algorithm, JwsError, PublicKey, type SharedKey, x509 } from '../src/index.ts';
import { dotted } from '../src/x509/fields.ts';

const { Certificate, ChainError, Check, X509Error } = x509;

/** The object identifier `dotted` writes, as DER. */
function oid(dotted: string): Bytes {
    const [top = 0, second = 0, ...rest] = dotted.split('.').map(Number);
    const bytes = [top * 40 + second, ...rest].flatMap((arc) => {
        const groups = [arc % 128];
        for (let left = Math.floor(arc / 128); left > 0; left = Math.floor(left / 128)) {
            groups.unshift((left % 128) | 0x80);
        }
        return groups;
    });
    return write(OID, Uint8Array.from(bytes));
}

const ED25519 = write(SEQUENCE, oid('1.3.101.112'));
const ECDSA_SHA256 = write(SEQUENCE, oid('1.2.840.10045.4.3.2'));
const COMMON_NAME = '2.5.4.3';

/** A name of one common name, unless it is empty. */
function name(common: string): Bytes {
    return common === ''
        ? write(SEQUENCE)
        : write(
              SEQUENCE,
              write(SET, write(SEQUENCE, oid(COMMON_NAME), write(UTF8_STRING, utf8(common)))),
          );
}

/** The signature the fake verifier holds for `key`'s of `message`: a digest of the two. */
function fake(key: PublicKey, message: Bytes): Bytes {
    const digest = sha256(joined([key.toSpki(), message]));
    return joined([digest, digest]);
}

/** What the fake verifier was handed, the last time it was asked. */
let handed: { readonly algorithm: Algorithm; readonly signature: Bytes } | undefined;

/** A verifier that holds the signatures `fake` makes, and those alone. */
async function verify(
    algorithm: Algorithm,
    key: SharedKey | PublicKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    handed = { algorithm, signature };
    const signer = key as PublicKey;
    const expected = fake(signer, message);
    return Promise.resolve(
        same(signature, signer.kind().startsWith('ec') ? expected : expected.subarray(0, 32)),
    );
}

/** A key of its own for each `byte`. */
function key(byte: number): PublicKey {
    return PublicKey.ed25519(new Uint8Array(32).fill(byte));
}

const P256 = PublicKey.ec('P-256', Uint8Array.of(0x04, ...new Uint8Array(64).fill(7)));

/** The constraints of an authority, and its right to sign certificates. */
const AUTHORITY = write(
    SEQUENCE,
    oid('2.5.29.19'),
    write(OCTET_STRING, write(SEQUENCE, write(BOOLEAN, Uint8Array.of(0xff)))),
);

/**
 * The certificate of `subject`'s `own` key, issued under `issuer` and signed by `by`, of the serial
 * number `serial` as it is written, and named as signed under `named` where it is given.
 */
function certificate(
    subject: string,
    own: PublicKey,
    issuer: string,
    by: PublicKey,
    extensions: readonly Bytes[] = [],
    serial: Bytes = Uint8Array.of(1),
    named?: Bytes,
): Bytes {
    const algorithm = named ?? (by.kind() === 'ed25519' ? ED25519 : ECDSA_SHA256);
    const tbs = write(
        SEQUENCE,
        write(explicit(0), write(INTEGER, Uint8Array.of(2))),
        write(INTEGER, serial),
        algorithm,
        name(issuer),
        write(
            SEQUENCE,
            write(UTC_TIME, utf8('250101000000Z')),
            write(UTC_TIME, utf8('350101000000Z')),
        ),
        name(subject),
        own.toSpki(),
        ...(extensions.length === 0 ? [] : [write(explicit(3), write(SEQUENCE, ...extensions))]),
    );
    const signature =
        by.kind() === 'ed25519'
            ? fake(by, tbs).subarray(0, 32)
            : (signatureToDer('P-256', fake(by, tbs)) ?? new Uint8Array());
    return write(SEQUENCE, tbs, algorithm, write(BIT_STRING, Uint8Array.of(0), signature));
}

const MOMENT = new Date('2027-01-15T08:00:00Z');
const ROOT = Certificate.read(certificate('Root', key(1), 'Root', key(1), [AUTHORITY]));

test('a key certified by an authority the root signed reads back to it, and its signatures reach the verifier', async () => {
    const authority = Certificate.read(certificate('Authority', P256, 'Root', key(1), [AUTHORITY]));
    const own = Certificate.read(certificate('leaf.example', key(3), 'Authority', P256));
    await new Check([ROOT], MOMENT).verify(verify, [own, authority]);
    // The root signed last, with Ed25519, and the authority before it with ECDSA, which reaches
    // the verifier as `r` and `s` at the length of the curve.
    expect(handed?.algorithm).toBe('Ed25519');
    const check = new Check([ROOT], MOMENT);
    await check.verify(verify, [own, authority, ROOT]);
    handed = undefined;
    await expect(check.verify(verify, [own])).rejects.toThrow(ChainError);
    expect(handed).toBeUndefined();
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
    await expect(late.ignoringTheKeysDates().verify(verify, [own])).resolves.toBeUndefined();
    await expect(late.verify(verify, [own])).rejects.toMatchObject({ kind: 'out_of_date' });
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
    ];
    for (const [kind, message] of certificates) {
        const error = new X509Error(kind);
        expect([error.name, error.kind, error.message]).toEqual(['X509Error', kind, message]);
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
        ['unsigned', 'a certificate of the chain is not signed by its issuer'],
        ['no_root', 'the chain does not end in a certificate one of the roots signed'],
    ];
    for (const [kind, message] of chains) {
        const error = new ChainError(kind);
        expect([error.name, error.kind, error.message]).toEqual(['ChainError', kind, message]);
        const token = new JwsError(error);
        expect([token.kind, token.chain]).toEqual([kind, error]);
        expect(token.message).toBe(`the token's certificates do not vouch for its key: ${message}`);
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
    for (const type of ['2.5.29.37', '2.5.29.17', '2.5.29.32', '2.5.29.14', '2.5.29.35']) {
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
