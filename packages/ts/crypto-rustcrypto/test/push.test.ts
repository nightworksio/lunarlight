import { utf8 } from '@nightworksio/lunarlight-shared';
import {
    AgreementPrivateKey,
    AuthSecret,
    CryptoError,
    SharedKey,
    Subscription,
} from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { takes } from '../src/agreement.ts';
import { agreed, agreementPublic, openCoded, openPush, sealCoded, sealPush } from '../src/index.ts';
import { handed } from './handed.ts';

/** The browser's private key and authentication secret of RFC 8291, section 5. */
const RECEIVER = 'q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94';
const AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

const receiver = (): AgreementPrivateKey =>
    AgreementPrivateKey.fromBase64url(Secret.named('RECEIVER', RECEIVER));
const auth = (): AuthSecret => AuthSecret.fromBase64url(Secret.named('AUTH', AUTH));

async function failure(sealing: () => Promise<unknown>): Promise<CryptoError> {
    try {
        await sealing();
    } catch (error) {
        if (error instanceof CryptoError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was done');
}

test('a message sealed with the host’s bytes opens for its browser alone', async () => {
    const to = new Subscription(await agreementPublic(receiver()), auth());
    const sealed = await sealPush(to, utf8('wake'), 20);
    expect(sealed).toHaveLength(86 + 4 + 1 + 20 + 16);
    expect(await sealPush(to, utf8('wake'), 20)).not.toEqual(sealed);
    expect(await openPush(receiver(), auth(), sealed)).toEqual(utf8('wake'));
    const key = SharedKey.of(SecretBytes.of(utf8('keying material')));
    const coded = await sealCoded(key, 25, utf8('a1'), utf8('x'.repeat(40)));
    expect(await openCoded(key, coded)).toEqual(utf8('x'.repeat(40)));
});

test('a source that throws seals nothing', async () => {
    const to = new Subscription(await agreementPublic(receiver()), auth());
    const error = await failure(() =>
        sealPush(to, utf8('x'), 0, () => {
            throw new Error('no bytes');
        }),
    );
    expect([error.kind, error.secretName]).toEqual(['unsealable', 'AUTH']);
});

test('what the coding cannot write is refused', async () => {
    const to = new Subscription(await agreementPublic(receiver()), auth());
    expect((await failure(() => sealPush(to, utf8('x'), -1))).kind).toBe('too_long');
    expect((await failure(() => sealPush(to, utf8('x'), Number.MAX_SAFE_INTEGER))).kind).toBe(
        'too_long',
    );
    // A padding that is no whole number of bytes is no count Rust could be handed.
    for (const padding of [1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 53]) {
        expect((await failure(() => sealPush(to, utf8('x'), padding))).kind).toBe('too_long');
    }
    const key = SharedKey.of(SecretBytes.named('IKM', utf8('keying material')));
    const none = (): void => {
        throw new Error('no bytes');
    };
    for (const [recordSize, keyId] of [
        [17, new Uint8Array()],
        [18.5, new Uint8Array()],
        [0x1_0000_0000, new Uint8Array()],
        [18, new Uint8Array(256)],
    ] as const) {
        // Refused as a coding before a byte is asked for, of a source that has none.
        const error = await failure(() => sealCoded(key, recordSize, keyId, utf8('x'), none));
        expect([error.kind, error.secretName]).toEqual(['uncodable', undefined]);
    }
    const unsealable = await failure(() => sealCoded(key, 18, new Uint8Array(), utf8('x'), none));
    expect([unsealable.kind, unsealable.secretName]).toEqual(['unsealable', 'IKM']);
    expect(await sealCoded(key, 0xffff_ffff, new Uint8Array(255), new Uint8Array())).toHaveLength(
        21 + 255 + 17,
    );
});

test('a scalar of the curve is not zero and below its order', async () => {
    expect(takes(Uint8Array.of(...new Uint8Array(31), 1))).toBe(true);
    expect(takes(new Uint8Array(32))).toBe(false);
    expect(takes(new Uint8Array(32).fill(0xff))).toBe(false);
    expect(takes(new Uint8Array(31).fill(1))).toBe(false);
    // The order itself, and the scalar below it.
    const order = 'ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551';
    expect(takes(Uint8Array.from(Buffer.from(order, 'hex')))).toBe(false);
    expect(takes(Uint8Array.from(Buffer.from(order.replace(/51$/u, '50'), 'hex')))).toBe(true);
    const zero = AgreementPrivateKey.of(SecretBytes.named('ZERO', new Uint8Array(32)));
    const error = await failure(() => agreementPublic(zero));
    expect([error.kind, error.secretName]).toEqual(['refused', 'ZERO']);
});

test('an agreed secret is named after no secret, as Rust’s is not', async () => {
    const secret = await agreed(receiver(), await agreementPublic(receiver()));
    expect([secret.name(), String(secret)]).toEqual([undefined, '[REDACTED]']);
});

test('a body changed by its caller while it is opened opens as it was handed in', async () => {
    const key = SharedKey.of(SecretBytes.of(utf8('keying material')));
    const coded = await sealCoded(key, 25, utf8('a1'), utf8('x'.repeat(40)));
    const opening = openCoded(key, coded);
    coded.fill(0);
    expect(await opening).toEqual(utf8('x'.repeat(40)));
});

test('a record past the 256th is sealed under the nonce its number makes, big-endian', async () => {
    const material = utf8('keying material');
    const key = SharedKey.of(SecretBytes.of(material));
    // Records of one byte each, so that there are 300 of them.
    const plain = Uint8Array.from({ length: 300 }, (_, at) => at);
    const coded = await sealCoded(key, 18, new Uint8Array(), plain, (bytes) => {
        bytes.fill(7);
    });
    expect(await openCoded(key, coded)).toEqual(plain);
    // RFC 8188, section 2.2 and 2.3, worked out here alone.
    const salt = new Uint8Array(16).fill(7);
    const ikm = await crypto.subtle.importKey('raw', material, 'HKDF', false, ['deriveBits']);
    const derived = async (info: string, length: number): Promise<Uint8Array<ArrayBuffer>> =>
        new Uint8Array(
            await crypto.subtle.deriveBits(
                { name: 'HKDF', hash: 'SHA-256', salt, info: utf8(info) },
                ikm,
                length * 8,
            ),
        );
    const content = await crypto.subtle.importKey(
        'raw',
        await derived('Content-Encoding: aes128gcm\0', 16),
        'AES-GCM',
        false,
        ['decrypt'],
    );
    const nonce = await derived('Content-Encoding: nonce\0', 12);
    // Record 257 is 0x0101.
    nonce.set([Number(nonce[10]) ^ 1, Number(nonce[11]) ^ 1], 10);
    const header = 16 + 4 + 1;
    const record = coded.subarray(header + 257 * 18, header + 258 * 18);
    const opened = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: nonce }, content, record);
    expect([...new Uint8Array(opened)]).toEqual([257 % 256, 1]);
});

test('no key a message is sealed or opened under can be exported but the drawn one, whose public half is read', async () => {
    const to = new Subscription(await agreementPublic(receiver()), auth());
    const flags = async (run: () => Promise<unknown>): Promise<unknown[]> =>
        (await handed(run)).imported.map(({ format, algorithm, extractable }) => [
            format,
            algorithm,
            extractable,
        ]);
    const sealed = await sealPush(to, utf8('wake'));
    const derivation = [
        ['raw', 'HKDF', false],
        ['raw', 'HKDF', false],
        ['raw', 'HKDF', false],
        ['raw', 'AES-GCM', false],
    ];
    expect(await flags(() => sealPush(to, utf8('wake')))).toEqual([
        ['raw', 'ECDH', false],
        ['pkcs8', 'ECDH', true],
        ...derivation,
    ]);
    expect(await flags(() => openPush(receiver(), auth(), sealed))).toEqual([
        ['pkcs8', 'ECDH', true],
        ['raw', 'ECDH', false],
        ...derivation,
    ]);
});
