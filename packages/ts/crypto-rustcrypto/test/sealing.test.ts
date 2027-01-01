import { utf8 } from '@nightworksio/lunarlight-shared';
import {
    type Cipher,
    CryptoError,
    type Sealing,
    SealingKey,
    SharedKey,
} from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    chacha20,
    chacha20Poly1305Opened,
    chacha20Poly1305Sealed,
    poly1305,
} from '../src/chacha.ts';
import { open, openEarlier, openUnder, seal, sealUnder } from '../src/index.ts';
import { tables } from '../../tools/files.ts';
import { leftovers } from '../../tools/leftovers.ts';
import { handed, wiped } from './handed.ts';
import { fromHex, hex } from '@nightworksio/lunarlight-encoding';

function bytes(text: string): Uint8Array<ArrayBuffer> {
    const read = fromHex(text);
    if (read === undefined) {
        throw new TypeError('the test writes hex');
    }
    return read;
}

/** The key 00 01 … 1f, RFC 8439's own in sections 2.3.2 and 2.4.2. */
const COUNTING = Uint8Array.from({ length: 32 }, (_, at) => at);

/** RFC 8439's text of sections 2.4.2 and 2.8.2. */
const SUNSCREEN = utf8(
    "Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.",
);

describe('ChaCha20-Poly1305 of RFC 8439', () => {
    test('the block of section 2.3.2', () => {
        const stream = chacha20(COUNTING, 1, bytes('000000090000004a00000000'), new Uint8Array(64));
        expect(hex(stream)).toBe(
            '10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4e' +
                'd2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e',
        );
    });

    test('the text of section 2.4.2, over two blocks and part of a third', () => {
        const nonce = bytes('000000000000004a00000000');
        const sealed = chacha20(COUNTING, 1, nonce, SUNSCREEN);
        expect(hex(sealed)).toBe(
            '6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0b' +
                'f91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d8' +
                '07ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab7793736' +
                '5af90bbf74a35be6b40b8eedf2785e42874d',
        );
        expect(chacha20(COUNTING, 1, nonce, sealed)).toEqual(SUNSCREEN);
    });

    test('the tag of section 2.5.2, and tags whose sum passes the prime, as OpenSSL makes them', () => {
        const cases: readonly (readonly [string, Uint8Array<ArrayBuffer>, string])[] = [
            [
                '85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b',
                utf8('Cryptographic Forum Research Group'),
                'a8061dc1305136c6c22b8baf0c0127a9',
            ],
            [`02${'00'.repeat(31)}`, bytes('ff'.repeat(16)), `03${'00'.repeat(15)}`],
            [
                `02${'00'.repeat(15)}${'ff'.repeat(16)}`,
                bytes(`02${'00'.repeat(15)}`),
                `03${'00'.repeat(15)}`,
            ],
            [
                `01${'00'.repeat(31)}`,
                bytes(`${'ff'.repeat(16)}f0${'ff'.repeat(15)}11${'00'.repeat(15)}`),
                `05${'00'.repeat(15)}`,
            ],
            [
                `01${'00'.repeat(31)}`,
                bytes(`fb${'fe'.repeat(15)}${'01'.repeat(16)}`),
                `fc${'ff'.repeat(15)}`,
            ],
            [`05${'00'.repeat(31)}`, bytes('ff'.repeat(16)), `05${'00'.repeat(15)}`],
            ['ff'.repeat(32), bytes('ff'.repeat(33)), '86fa6a437bf4ec24a274504dc37495bc'],
        ];
        for (const [key, message, tag] of cases) {
            expect(hex(poly1305(bytes(key), message))).toBe(tag);
        }
        expect(hex(poly1305(new Uint8Array(32), new Uint8Array()))).toBe('00'.repeat(16));
    });

    test('the sealed text of section 2.8.2, opened only as it was sealed', () => {
        const key = Uint8Array.from({ length: 32 }, (_, at) => 0x80 + at);
        const nonce = bytes('070000004041424344454647');
        const bound = bytes('50515253c0c1c2c3c4c5c6c7');
        const sealed = chacha20Poly1305Sealed(key, nonce, bound, SUNSCREEN);
        expect(hex(sealed)).toBe(
            'd31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d6' +
                '3dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b36' +
                '92ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc' +
                '3ff4def08e4b7a9de576d26586cec64b6116' +
                '1ae10b594f09e26a7e902ecbd0600691',
        );
        expect(chacha20Poly1305Opened(key, nonce, bound, sealed)).toEqual(SUNSCREEN);
        for (const at of [0, sealed.length - 17, sealed.length - 16, sealed.length - 1]) {
            const changed = sealed.slice();
            changed[at] = (changed[at] ?? 0) ^ 1;
            expect(chacha20Poly1305Opened(key, nonce, bound, changed)).toBeUndefined();
        }
        expect(chacha20Poly1305Opened(key, nonce, utf8('other'), sealed)).toBeUndefined();
        expect(chacha20Poly1305Opened(new Uint8Array(32), nonce, bound, sealed)).toBeUndefined();
    });

    test('a value sealed and opened leaves no byte of the key stream, the one-time key or a limb', () => {
        const key = Uint8Array.from({ length: 32 }, (_, at) => 0x80 + at);
        const nonce = bytes('070000004041424344454647');
        const bound = bytes('50515253c0c1c2c3c4c5c6c7');
        // Two blocks and part of a third, so that a block is drawn after another.
        const plain = Uint8Array.from({ length: 2 * 64 + 5 }, (_, at) => at);
        let sealed = new Uint8Array();
        const sealing = leftovers(() => {
            sealed = chacha20Poly1305Sealed(key, nonce, bound, plain);
        });
        const text = sealed.subarray(0, plain.length);
        const tag = sealed.subarray(plain.length);
        const lengths = (length: number): string => hex(Uint8Array.of(length, 0, 0, 0, 0, 0, 0, 0));
        // What the tag is taken over: the bound data and the text, each padded to 16 bytes, and
        // their lengths.
        const data = `${hex(bound)}${'00'.repeat(4)}${hex(text)}${'00'.repeat(11)}${lengths(12)}${lengths(133)}`;
        expect(sealing).toEqual([
            hex(text),
            hex(sealed),
            data,
            lengths(12),
            lengths(133),
            hex(tag),
        ]);
        let opened: Uint8Array | undefined;
        const opening = leftovers(() => {
            opened = chacha20Poly1305Opened(key, nonce, bound, sealed);
        });
        expect(hex(opened ?? new Uint8Array())).toBe(hex(plain));
        expect(opening).toEqual([data, lengths(12), lengths(133), hex(tag), hex(plain)]);
    });
});

/** The key the Rust adapter's tests seal under, and what they seal. */
const key = (): SharedKey => SharedKey.fromText(Secret.named('APP', "the App's key"));
/** The bytes 0 to 27 drawn: a salt and a nonce. */
const DRAWN = (bytes: Uint8Array<ArrayBuffer>): void => {
    bytes.set(Uint8Array.from({ length: bytes.length }, (_, at) => at));
};

/** How long a sealed value's salt, nonce and tag are, as the crate's tables say. */
const {
    salt_length: SALT,
    nonce_length: NONCE,
    tag_length: TAG,
} = tables('crypto')['SEALED'] as { salt_length: number; nonce_length: number; tag_length: number };

describe('the Sealer port', () => {
    test('a value is sealed with either cipher as the Rust adapter and OpenSSL seal it', async () => {
        const drawn = '000102030405060708090a0b0c0d0e0f101112131415161718191a1b';
        const sealedBy: readonly (readonly [Cipher | undefined, string])[] = [
            [undefined, `${drawn}c8da09ea83282817026746170c400bff0e69fd635f06def3014a`],
            ['AES-256-GCM', `${drawn}c8da09ea83282817026746170c400bff0e69fd635f06def3014a`],
            ['ChaCha20-Poly1305', `${drawn}667bd85be5782fecb45b7838a00ce6cb699e103f5f6daa3a4554`],
        ];
        for (const [cipher, expected] of sealedBy) {
            const token: Sealing = { purpose: 'token', bound: utf8('bound'), cipher };
            const sealed = await seal(key(), token, utf8('ghs_minted'), DRAWN);
            expect(hex(sealed)).toBe(expected);
            const opened = await open(key(), token, sealed);
            expect(opened).toBeInstanceOf(SecretBytes);
            expect(opened.expose()).toEqual(utf8('ghs_minted'));
            expect(opened.name).toBeUndefined();
        }
    });

    test('a value opens only under its key, purpose, data and cipher, unchanged', async () => {
        for (const cipher of ['AES-256-GCM', 'ChaCha20-Poly1305'] as const) {
            const other: Cipher = cipher === 'AES-256-GCM' ? 'ChaCha20-Poly1305' : 'AES-256-GCM';
            const token: Sealing = { purpose: 'token', bound: utf8('bound'), cipher };
            const sealed = await seal(key(), token, utf8('ghs_minted'));
            expect([SALT, NONCE, TAG]).toEqual([16, 12, 16]);
            expect(sealed).toHaveLength(SALT + NONCE + 10 + TAG);
            const again = await seal(key(), token, utf8('ghs_minted'));
            expect(again.subarray(0, SALT)).not.toEqual(sealed.subarray(0, SALT));
            expect(again.subarray(SALT, SALT + NONCE)).not.toEqual(
                sealed.subarray(SALT, SALT + NONCE),
            );
            const refused = async (
                sealing: Sealing,
                value: Uint8Array<ArrayBuffer>,
                under = key(),
            ): Promise<void> => {
                const refusal = open(under, sealing, value);
                await expect(refusal).rejects.toBeInstanceOf(CryptoError);
                await expect(refusal).rejects.toMatchObject({
                    kind: 'unsealed',
                    secretName: under.name(),
                });
            };
            await refused({ ...token, purpose: 'other' }, sealed);
            await refused({ ...token, bound: utf8('other') }, sealed);
            await refused({ ...token, cipher: other }, sealed);
            await refused(token, sealed, SharedKey.fromText(Secret.named('OTHER', 'another key')));
            for (const at of [0, SALT - 1, SALT, SALT + NONCE, sealed.length - 1]) {
                const changed = sealed.slice();
                changed[at] = (changed[at] ?? 0) ^ 1;
                await refused(token, changed);
            }
            await refused(token, sealed.slice(0, SALT + NONCE + TAG - 1));
            await refused(token, sealed.slice(0, SALT + NONCE - 1));
            await refused(token, sealed.slice(0, SALT - 1));
            await refused(token, new Uint8Array());
            const empty = await seal(key(), token, new Uint8Array());
            expect(empty).toHaveLength(SALT + NONCE + TAG);
            expect((await open(key(), token, empty)).expose()).toEqual(new Uint8Array());
        }
    });

    test('a value of the earlier form opens by name alone and as it was sealed', async () => {
        const nonce = '000102030405060708090a0b';
        for (const [cipher, text] of [
            ['AES-256-GCM', '47ec349fd84f0dda1c482d086372fa4ec7df8ddeac7f830d93c1'],
            ['ChaCha20-Poly1305', '2331508903256f5fb85b5c636dc3de7b469c366cbebcb3b0f60f'],
        ] as const) {
            const token: Sealing = { purpose: 'token', bound: utf8('bound'), cipher };
            const earlier = bytes(nonce + text);
            const opened = await openEarlier(key(), token, earlier);
            expect(opened.expose()).toEqual(utf8('ghs_minted'));
            const unsealed = { name: 'CryptoError', kind: 'unsealed', secretName: 'APP' };
            await expect(open(key(), token, earlier)).rejects.toMatchObject(unsealed);
            const sealed = await seal(key(), token, utf8('ghs_minted'));
            const short = earlier.slice(0, NONCE + TAG - 1);
            for (const other of [sealed, earlier.slice(0, -1), short, new Uint8Array()]) {
                await expect(openEarlier(key(), token, other)).rejects.toMatchObject(unsealed);
            }
            const empty = { ...token, purpose: 'other' };
            await expect(openEarlier(key(), empty, earlier)).rejects.toMatchObject(unsealed);
        }
    });

    test('nothing is sealed without a salt and a nonce, and a cipher of no name is refused', async () => {
        const token: Sealing = { purpose: 'token', bound: new Uint8Array() };
        const refusal = seal(key(), token, utf8('x'), () => {
            throw new RangeError('no bytes');
        });
        await expect(refusal).rejects.toBeInstanceOf(CryptoError);
        await expect(refusal).rejects.toMatchObject({ kind: 'unsealable', secretName: 'APP' });
        const unnamed = { ...token, cipher: 'chacha20-poly1305' } as unknown as Sealing;
        const named = new TypeError('no cipher is named "chacha20-poly1305"');
        await expect(seal(key(), unnamed, utf8('x'))).rejects.toThrow(named);
        await expect(open(key(), unnamed, new Uint8Array(40))).rejects.toThrow(named);
    });

    test('the copy of the key, and the key derived from it, are wiped once a value is sealed or opened, and neither can be exported', async () => {
        for (const cipher of ['AES-256-GCM', 'ChaCha20-Poly1305'] as const) {
            const token: Sealing = { purpose: 'token', bound: utf8('bound'), cipher };
            let sealed = new Uint8Array();
            const sealing = await handed(async () => {
                sealed = await seal(key(), token, utf8('ghs_minted'));
            });
            const opening = await handed(() => open(key(), token, sealed));
            for (const { imported, derived } of [sealing, opening]) {
                const cipherKey = cipher === 'AES-256-GCM' ? [['raw', 'AES-GCM', false, true]] : [];
                expect(
                    imported.map(({ format, algorithm, extractable, bytes }) => [
                        format,
                        algorithm,
                        extractable,
                        wiped(bytes),
                    ]),
                ).toEqual([['raw', 'HKDF', false, true], ...cipherKey]);
                expect(derived.map((bits) => [bits.length, wiped(bits)])).toEqual([[64, true]]);
            }
        }
    });
});

describe('a sealing key', () => {
    const held = SealingKey.of(SecretBytes.named('INVITE_KEY', COUNTING));
    const [bound, plain] = [utf8('invitation 42'), utf8('ada@example.com')];

    test('a value is sealed with a nonce of its own, and refused by the name of its key', async () => {
        const sealed = await sealUnder(held, bound, plain);
        const again = await sealUnder(held, bound, plain);
        expect(sealed).toHaveLength(1 + SALT + NONCE + plain.length + TAG);
        expect([sealed[0], again[0]]).toEqual([1, 1]);
        expect(again.subarray(1, 1 + SALT)).not.toEqual(sealed.subarray(1, 1 + SALT));
        expect((await openUnder(held, bound, sealed)).expose()).toEqual(plain);
        const unsealed = { kind: 'unsealed', secretName: 'INVITE_KEY' };
        for (const [data, value] of [
            [utf8('invitation 43'), sealed],
            [bound, sealed.subarray(1)],
            [bound, new Uint8Array()],
        ] as const) {
            await expect(openUnder(held, data, value)).rejects.toMatchObject(unsealed);
        }
    });

    test('nothing is sealed where no bytes are drawn', async () => {
        const undrawn = (): void => {
            throw new RangeError('no bytes');
        };
        await expect(sealUnder(held, bound, plain, undrawn)).rejects.toMatchObject({
            kind: 'unsealable',
            secretName: 'INVITE_KEY',
        });
    });
});
