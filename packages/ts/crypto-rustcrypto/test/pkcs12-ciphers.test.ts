// What a PKCS#12 bundle's keys are derived with and its older values are encrypted under, held to
// what OpenSSL answers.
import { type Bytes, utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { fromHex } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import { counting } from '../../tools/counting.ts';
import { derived, pbkdf2 } from '../src/pkcs12/derive.ts';
import { cbcOpened, rc2, tripleDes } from '../src/pkcs12/old.ts';

function unhex(text: string): Bytes {
    return fromHex(text) ?? new Uint8Array();
}

test('every hash derives for every use as OpenSSL does', async () => {
    // What `openssl kdf -keylen <length> -kdfopt digest:<hash> -kdfopt hexpass:<password> -kdfopt
    // hexsalt:<00 to 08> -kdfopt iter:3 -kdfopt id:<use> PKCS12KDF` answers, the password as a
    // `BMPString` ending in two zero bytes. The longest take more hashes than one.
    for (const [hash, expected, use] of [
        ['SHA-1', '9223aafcb4e2835c3cea1128cdd99fc428c1861e0a258fa9', 'key'],
        ['SHA-1', '3a7c749c0e496ddf', 'iv'],
        [
            'SHA-1',
            [
                '9223aafcb4e2835c3cea1128cdd99fc428c1861e0a258fa989df1978cb138c4ee966ee9415e571a2',
                'd161f14638a6199bc902b2e06b8f06ca49e00d503f4406f7ddbfece63a1e40d3ba5a1989892a3dc9',
                '5459940f289262da509ef218e5cc6db0c76b1e9c',
            ].join(''),
            'key',
        ],
        ['SHA-256', '1a0b61cf3e1cda1ca8693f43b0e6aaca778e886c7a91b14a403fe15cb5b8e519', 'mac'],
        [
            'SHA-384',
            [
                '63fad1ff4fcc3315a4952db38b6385eeda7e14747fe2cd619c3408e792cd6eb8005c7c08a4da7f3f',
                '2257fcc2911bc44d',
            ].join(''),
            'mac',
        ],
        [
            'SHA-512',
            [
                'e4d424d278eb4ec9688dac0f2499138c372bf0b80dba94895301ce68730349694db35329873d773f',
                'f1063fbc2c3889403f861797b81b1a0377b8f4aacbc3821f',
            ].join(''),
            'mac',
        ],
        [
            'SHA-512',
            [
                '12e9d73f86b71f25fb64e221868b82326ad5fda11ba5b9fdd399b7f9f3aec7dd7b48beb27b4ad2a4',
                '64839c20478c06344c84a3e9dcb66940278a267c0331087a8ee53fb3febb9fba38cb215cc4a3376d',
                '7e3e0a792d76ff76af1e679e75d6b95b916e62322b36829b646a677f4c301ab4835258625502fc4a',
                '0332fca7e61f4adc5730041659e01c0ad8902ac574235cf6b07214f38547e8b2800759b1dd49fe3f',
                'a1c5aa994853823640057d968ea0ff47cdba692d4cbcee253bc55dd5f007fd401c803a78b2972ff7',
            ].join(''),
            'key',
        ],
    ] as const) {
        const taken = await derived(
            hash,
            use,
            'Caf\u00e9 \u{1f600}',
            counting(9),
            3,
            expected.length / 2,
        );
        expect([hash, use, hex(taken)]).toEqual([hash, use, expected]);
    }
});

test('PBKDF2 derives over every hash', async () => {
    // RFC 6070's second case, and Python's `hashlib.pbkdf2_hmac` for the same password, salt and
    // count over the others.
    for (const [hash, expected] of [
        ['SHA-1', 'ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957'],
        ['SHA-256', 'ae4d0c95af6b46d32d0adff928f06dd02a303f8e'],
        ['SHA-384', '54f775c6d790f21930459162fc535dbf04a93918'],
        ['SHA-512', 'e1d9c16aa681708a45f5c7c4e215ceb66e011a2e'],
    ] as const) {
        const taken = await pbkdf2(hash, 'password', utf8('salt'), 2, 20);
        expect([hash, hex(taken)]).toEqual([hash, expected]);
    }
});

test('each old cipher opens what OpenSSL seals', () => {
    // What `openssl enc -<cipher> -K <00 01 …> -iv <00 to 07> -provider legacy` answers of `a value
    // sealed`.
    const iv = counting(8);
    for (const [cipher, length, sealed] of [
        [tripleDes, 24, '49723125a937a835aaf0dcca40bb0159'],
        [rc2, 16, '7dd2f726a231a27b889ab5a3c88d3726'],
        [rc2, 5, '6ca9fdcc903f514b34a1f9e8c51a011e'],
    ] as const) {
        const block = cipher(counting(length));
        const value = unhex(sealed);
        expect(cbcOpened(block, iv, value)).toEqual(utf8('a value sealed'));
        // An IV of another length and a value cut short or of nothing open nothing.
        expect(cbcOpened(block, counting(16), value)).toBeUndefined();
        expect(cbcOpened(block, iv, value.slice(1))).toBeUndefined();
        expect(cbcOpened(block, iv, new Uint8Array())).toBeUndefined();
    }
});

test('a padding that is not whole opens nothing', () => {
    // What `openssl enc` answers under triple DES in CBC, with `-nopad -K <00 to 17> -iv 00…`, of
    // blocks that end in each padding.
    const block = tripleDes(counting(24));
    // One that opens whole, but for an IV of two blocks.
    expect(cbcOpened(block, new Uint8Array(16), unhex('435b5b5323d376d2'))).toBeUndefined();
    for (const [sealed, expected] of [
        // Of one byte, of two of which the first is another, of two, and of a one after a two.
        ['435b5b5323d376d2', 'a value'],
        ['eccc81d82d7a7c5d', undefined],
        ['b265273e33f97029', 'sealed'],
        ['7b7f6d2c2ab8586e', 'sealed\u0002'],
        // Of none, of nine bytes in two blocks and in one, and of a whole block.
        ['082ac6c7d0783541', undefined],
        ['eb8fdc7683b76d0a3339c91f558f60b4', undefined],
        ['5c19fb9eec4817e0', undefined],
        ['a3cf6ec88bd97d73', ''],
        ['5c81a31ae8101ac0', 'value'],
    ] as const) {
        const opened = cbcOpened(block, new Uint8Array(8), unhex(sealed));
        const text = opened === undefined ? undefined : new TextDecoder().decode(opened);
        expect([sealed, text]).toEqual([sealed, expected]);
    }
});
