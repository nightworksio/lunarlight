// The DER reader `der` exports: tags of every class and form, numbers of more than one byte, and
// what is not read left where it was.
import { Document } from '@nightworksio/lunarlight-cbor';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test, vi } from 'vitest';

import { INTEGER, MOST_TAG_NUMBER, PRIVATE_KEY, armour, write } from '../src/der.ts';
import { CoseKey, KeyError, ML_DSA_44_LENGTH, PublicKey, der, pem } from '../src/index.ts';

const bytes = (...values: number[]): Uint8Array<ArrayBuffer> => Uint8Array.from(values);

describe('a tag', () => {
    test('says its class, its form and its number', () => {
        const tag = der.explicit(3);
        expect([der.tagClass(tag), der.tagConstructed(tag), der.tagNumber(tag)]).toEqual([
            'context',
            true,
            3,
        ]);
        expect(der.implicit(1)).toBe(der.tag('context', false, 1));
        expect(der.SEQUENCE).toBe(der.tag('universal', true, 16));
        expect(der.tagClass(der.tag('private', false, 9))).toBe('private');
        expect(der.tagClass(der.tag('application', true, 0))).toBe('application');
        // A number above every class's reads as the last class.
        expect(der.tagClass(2 ** 31)).toBe('private');
        expect(der.tagConstructed(INTEGER)).toBe(false);
    });

    test('is written as it is read, past 30 in more than one byte', () => {
        for (const tag of [
            der.SEQUENCE,
            der.explicit(0),
            der.implicit(30),
            der.tag('universal', false, 31),
            der.explicit(701),
            der.tag('application', false, 128),
            der.tag('private', true, MOST_TAG_NUMBER),
        ]) {
            const reader = new der.Reader(write(tag, bytes(1, 2)));
            expect(reader.element(tag)).toEqual(bytes(1, 2));
            expect(reader.empty()).toBe(true);
        }
        expect(write(der.explicit(701))).toEqual(bytes(0xbf, 0x85, 0x3d, 0x00));
        // A group of zero past the first is no group that ends the number.
        const reader = new der.Reader(bytes(0x9f, 0x81, 0x80, 0x00, 0x00));
        expect(reader.any()?.tag).toBe(der.implicit(2 ** 14));
        expect(reader.empty()).toBe(true);
    });
});

describe('a length', () => {
    const element = (...head: number[]): Uint8Array<ArrayBuffer> =>
        bytes(der.OCTET_STRING, ...head, ...new Array<number>(0x80).fill(1));

    test('of 128 bytes or more is written in the fewest bytes after the first, and read', () => {
        const read = new der.Reader(element(0x81, 0x80)).any();
        expect(read?.content).toHaveLength(0x80);
    });

    test('that is indefinite, or written with a zero first, is refused', () => {
        for (const head of [[0x80], [0x82, 0x00, 0x80]]) {
            const reader = new der.Reader(element(...head));
            expect(reader.any(), String(head)).toBeUndefined();
            expect(reader.rest()).toEqual(element(...head));
        }
    });
});

test('what is not read is left as it was', () => {
    const reader = new der.Reader(bytes(0x02, 0x01, 0x80, 0x05, 0x00));
    expect(reader.unsigned()).toBeUndefined();
    expect(reader.version()).toBeUndefined();
    expect(reader.rest()).toEqual(bytes(0x02, 0x01, 0x80, 0x05, 0x00));
    expect(reader.peek()).toBe(INTEGER);
    expect(new der.Reader(undefined).peek()).toBeUndefined();
    expect(der.unsigned(bytes(0x00, 0x80))).toEqual(bytes(0x80));
    expect(der.unsigned(undefined)).toBeUndefined();
});

describe('an ML-DSA key', () => {
    test('is as long as its parameter set says, and of ML-DSA', () => {
        const key = PublicKey.mlDsa('ml_dsa_44', new Uint8Array(ML_DSA_44_LENGTH).fill(3));
        expect([key.kind(), key.bits(), key.toJwk(), key.toPkcs1()]).toEqual([
            'ml_dsa_44',
            ML_DSA_44_LENGTH * 8,
            undefined,
            undefined,
        ]);
        expect(key.material()).toEqual({
            kind: 'ml_dsa',
            parameters: 'ml_dsa_44',
            key: new Uint8Array(ML_DSA_44_LENGTH).fill(3),
        });
        expect(() => PublicKey.mlDsa('ml_dsa_65', new Uint8Array(ML_DSA_44_LENGTH))).toThrow(
            new KeyError('invalid'),
        );
        expect(() => PublicKey.mlDsa('ed25519', new Uint8Array(32))).toThrow(
            new KeyError('unsupported'),
        );
    });

    test('is read from a COSE key with the algorithm it names', () => {
        const pub = new Uint8Array(ML_DSA_44_LENGTH).fill(3);
        // {1: 7, 3: -48, -1: pub}
        const cose = bytes(0xa3, 0x01, 0x07, 0x03, 0x38, 0x2f, 0x20, 0x59, 0x05, 0x20, ...pub);
        const read = PublicKey.fromCose(cose);
        expect(read).toBeInstanceOf(CoseKey);
        expect([read.algorithm(), read.length(), read.key().kind()]).toEqual([
            'MlDsa44',
            cose.length,
            'ml_dsa_44',
        ]);
    });

    test('of EC2 is refused where its coordinates are of two lengths, which a point of the curve is not', () => {
        // {1: 2, 3: -7, -1: 1, -2: x of 31 bytes, -3: y of 33}
        const cose = bytes(
            ...[0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x1f],
            ...new Array<number>(31).fill(1),
            ...[0x22, 0x58, 0x21],
            ...new Array<number>(33).fill(1),
        );
        expect(() => PublicKey.fromCose(cose)).toThrow(new KeyError('invalid'));
    });

    test('passes on what goes wrong that is no refusal of its bytes', () => {
        const broken = new RangeError('out of memory');
        const reading = vi.spyOn(Document, 'readPrefix').mockImplementation(() => {
            throw broken;
        });
        try {
            expect(() => PublicKey.fromCose(bytes(0xa0))).toThrow(broken);
        } finally {
            reading.mockRestore();
        }
    });
});

describe('the writers', () => {
    test('write the one spelling the reader takes', () => {
        expect(der.header(der.SEQUENCE, 0)).toEqual(bytes(0x30, 0));
        expect(der.header(der.OCTET_STRING, 128)).toEqual(bytes(0x04, 0x81, 0x80));
        expect(der.header(der.OCTET_STRING, 256)).toEqual(bytes(0x04, 0x82, 0x01, 0x00));
        expect(der.write(der.SEQUENCE, der.integer(bytes(0, 0x80)))).toEqual(
            bytes(0x30, 4, 0x02, 2, 0x00, 0x80),
        );
        expect(der.integer(bytes())).toEqual(bytes(0x02, 1, 0x00));
        expect(der.integer(bytes(0, 0, 0x7f))).toEqual(bytes(0x02, 1, 0x7f));
    });
});

describe('a tag made from its one byte', () => {
    test('is the tag the reader reads from that byte, and none where a longer one opens', () => {
        expect(der.tagFromByte(0x30)).toBe(der.SEQUENCE);
        expect(der.tagFromByte(0xa0)).toBe(der.explicit(0));
        expect(der.tagFromByte(0xfe)).toBe(der.tag('private', true, 30));
        for (let byte = 0; byte <= 0xff; byte += 1) {
            const made = der.tagFromByte(byte);
            expect(made, String(byte)).toBe(new der.Reader(bytes(byte, 0)).peek());
            expect(made === undefined, String(byte)).toBe((byte & 0x1f) === 0x1f);
        }
        // -2 and 0x1fe are each stored in a byte as 0xfe, which opens a tag of its own.
        for (const byte of [-1, -2, 0x100, 0x1fe, 1.5, Number.NaN]) {
            expect(der.tagFromByte(byte), String(byte)).toBeUndefined();
        }
    });
});

describe('a PEM block', () => {
    test('is written and read back with its label', () => {
        const block = pem.armour('CERTIFICATE', bytes(1, 2, 3));
        expect(block).toBe('-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n');
        expect(pem.unarmour(`\n${block} `)).toEqual({ label: 'CERTIFICATE', der: bytes(1, 2, 3) });
        expect(pem.unarmour(pem.armour('', bytes())).label).toBe('');
    });

    test('of a private key is neither written nor read', () => {
        for (const label of [
            'PRIVATE KEY',
            'EC PRIVATE KEY',
            'ENCRYPTED PRIVATE KEY',
            'PGP PRIVATE KEY BLOCK',
        ]) {
            expect(() => pem.armour(label, bytes(1))).toThrow(
                expect.objectContaining({ kind: 'private', name: 'PemError' }),
            );
            const block = `-----BEGIN ${label}-----\nnot base64!\n-----END ${label}-----\n`;
            expect(() => pem.unarmour(block)).toThrow(expect.objectContaining({ kind: 'private' }));
        }
    });

    test('of a private key is written from one secret into another, named as it is', () => {
        const der = Uint8Array.from({ length: 100 }, (_, at) => at);
        const block = pem.armourPrivate(SecretBytes.named('SIGNING_KEY', der));
        expect(block.name).toBe('SIGNING_KEY');
        expect(String(block)).toBe('[REDACTED:SIGNING_KEY]');
        expect(block.expose()).toBe(armour(der, PRIVATE_KEY));
        expect(
            block
                .expose()
                .split('\n')
                .map((line) => line.length),
        ).toEqual([27, 64, 64, 8, 25, 0]);
        const unnamed = pem.armourPrivate(SecretBytes.of(bytes()));
        expect(unnamed.name).toBeUndefined();
        expect(unnamed.expose()).toBe(armour(bytes(), PRIVATE_KEY));
    });

    test('has a label RFC 7468 allows, and is one block alone', () => {
        for (const label of [' A', 'A ', 'A  B', 'A- B', '-A', 'A-', 'A--B', 'A\tB', 'É']) {
            expect(() => pem.armour(label, bytes(1)), label).toThrow(
                expect.objectContaining({ kind: 'label' }),
            );
        }
        expect(pem.unarmour(pem.armour('A-B C!', bytes(1))).label).toBe('A-B C!');
        expect(pem.unarmour(pem.armour('PGP PUBLIC KEY BLOCK', bytes(1))).der).toEqual(bytes(1));
        const block = pem.armour('X509 CRL', bytes(1));
        for (const text of [`${block}${block}`, 'AQ==', `x${block}`]) {
            expect(() => pem.unarmour(text)).toThrow(expect.objectContaining({ kind: 'armour' }));
        }
        const broken = '-----BEGIN A-----\nnot base64!\n-----END A-----\n';
        expect(() => pem.unarmour(broken)).toThrow(expect.objectContaining({ kind: 'armour' }));
        for (const text of [
            // Eleven other characters where the opening line starts.
            '-----BEGAN A-----\nAQ==\n-----END A-----',
            // An end whose dashes are not last.
            '-----BEGIN A-----\nAQ==\n-----END Aabcde',
            // No end at all, though the text ends in the label and dashes.
            '-----BEGIN A-----AQIDAQIDA-----',
        ]) {
            expect(() => pem.unarmour(text), text).toThrow(
                expect.objectContaining({ kind: 'armour' }),
            );
        }
        // Two blocks of a private key are no block, which is said before the label is read.
        const two = `-----BEGIN PRIVATE KEY-----\nAQ==\n-----END PRIVATE KEY-----\n`;
        expect(() => pem.unarmour(`${two}${two}`)).toThrow(
            expect.objectContaining({ kind: 'armour' }),
        );
        const kinds = ['armour', 'label', 'private'] as const;
        expect(kinds.map((kind) => new pem.PemError(kind).message)).toEqual([
            'the text is not one PEM block with nothing around it',
            'the label is not printable ASCII with single spaces or hyphens between words',
            'the block holds a private key, which is read and written as a PrivateKey',
        ]);
        expect(kinds.map((kind) => new pem.PemError(kind).said.id)).toEqual(
            kinds.map((kind) => `crypto.pem.${kind}`),
        );
    });
});
