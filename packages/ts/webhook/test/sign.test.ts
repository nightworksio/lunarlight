import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { KeyError } from '@nightworksio/lunarlight-crypto';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import {
    type Outgoing,
    PrivateKey,
    type Scheme,
    Unsigned,
    type UnsignedKind,
    verify,
} from '../src/index.ts';
import { UNSIGNED_KINDS, sign } from '../src/sign.ts';
import { PRIVATE_PEM, signingFailures } from './signed.ts';

const SECRET = 'an invented signing secret';
const at = new Date(1_800_000_000_000);
const body = new TextEncoder().encode('{}');
const shared = { secret: Secret.of(SECRET) };

async function refused(signing: Promise<unknown>): Promise<UnsignedKind> {
    try {
        await signing;
    } catch (error) {
        if (error instanceof Unsigned) {
            return error.kind;
        }
        throw error;
    }
    throw new Error('it was signed');
}

const outgoing = (more: Partial<Outgoing> = {}): Outgoing => ({ body, at, ...more });

test('every delivery a vector accepts as signed is signed again to the same answer', async () => {
    expect(await signingFailures(vectorsOf('webhook'))).toEqual([]);
});

test('a stamped delivery carries its time and is accepted', async () => {
    const scheme = { kind: 'stamped', header: 'x-signature' } as const;
    const written = await sign(scheme, shared, outgoing());
    expect(written).toHaveLength(1);
    expect(written[0]?.[0]).toBe('x-signature');
    expect(written[0]?.[1]).toMatch(/^t=1800000000,v1=[0-9a-f]{64}$/);
    await expect(
        verify(scheme, { headers: written, body, keys: [shared], clock: new StoppedClock(at) }),
    ).resolves.toMatchObject({ proof: 'signed' });
});

test('a stamp may name its signature by another label', async () => {
    const scheme = { kind: 'stamped', header: 'x-hub-signature', label: 'sha256' } as const;
    const written = await sign(scheme, shared, outgoing());
    expect(written[0]?.[1]).toMatch(/^t=1800000000,sha256=/);
    const delivery = { headers: written, body, keys: [shared], clock: new StoppedClock(at) };
    await expect(verify(scheme, delivery)).resolves.toMatchObject({ proof: 'signed' });
    await expect(
        verify({ kind: 'stamped', header: 'x-hub-signature' }, delivery),
    ).rejects.toThrow();
});

test('a label no delivery can carry is not signed under', async () => {
    for (const label of ['', 't', 'v1,v2', 'v1=v2']) {
        const scheme = { kind: 'stamped', header: 'x-signature', label } as const;
        expect(await refused(sign(scheme, shared, outgoing()))).toBe('label');
    }
    expect(new Unsigned('label').message).toBe(
        'the scheme names its signatures by a label no delivery can carry',
    );
});

test('an id, a key id or a scheme no header can hold is refused, and one it can is written', async () => {
    const standard = { secret: Secret.of('whsec_c2VjcmV0') };
    for (const id of [
        'msg_1\r\nx-injected: 1',
        'msg_1\n',
        '\rmsg_1',
        'msg\u00001',
        ' msg_1',
        'msg_1\t',
        'msg_é',
    ]) {
        expect(await refused(sign('standard_webhooks', standard, outgoing({ id }))), id).toBe(
            'unwritable',
        );
    }
    expect(await refused(sign('standard_webhooks', standard, outgoing({ id: 'a.b\n' })))).toBe(
        'no_id',
    );
    for (const id of ['msg 1', 'msg\t1']) {
        const written = await sign('standard_webhooks', standard, outgoing({ id }));
        expect(written[2]).toEqual(['webhook-id', id]);
    }
    await expect(sign('github', shared, outgoing({ id: 'a\nb' }))).resolves.toHaveLength(1);
    const sent = { method: 'POST', url: 'https://hooks.example/sms' };
    const named = { ...shared, id: 'k1\r\nx-injected: 1' };
    expect(await refused(sign('twilio', named, outgoing({ sent })))).toBe('unwritable');
    // An id that the header of settings would read as settings of its own.
    for (const id of ['k1,algorithm=HMAC_SHA1', 'k1=k2', ',', '=']) {
        const settled = sign('twilio', { ...shared, id }, outgoing({ sent }));
        expect(await refused(settled), id).toBe('unwritable');
    }
    // Where the scheme has no header of settings, the id is written in none.
    await expect(sign('github', { ...shared, id: 'k1,k2=v' }, outgoing())).resolves.toHaveLength(1);
    const body = (header: string, prefix: string) =>
        ({ kind: 'body', header, prefix, hash: 'sha256', encoding: 'hex' }) as const;
    for (const scheme of [
        body('x-signature\r\nx-injected', ''),
        body('x signature', ''),
        body('', ''),
        body('x-signature', 'sha256=\n'),
        body('x-signature', ' sha256='),
        { kind: 'stamped', header: 'x-signature\n' } as const,
        { kind: 'stamped', header: 'x-signature', label: 'v1\r\nx-injected: 1' } as const,
    ]) {
        expect(await refused(sign(scheme, shared, outgoing()))).toBe('unwritable');
    }
    await expect(sign(body('x-signature', 'sha256 '), shared, outgoing())).resolves.toHaveLength(1);
    expect(new Unsigned('unwritable').message).toBe(
        'a header it would write cannot be written as one header',
    );
});

test('forgejo writes gitea’s header beside its own', async () => {
    const written = await sign('forgejo_gitea', shared, outgoing());
    expect(written.map(([name]) => name)).toEqual(['x-forgejo-signature', 'x-gitea-signature']);
    expect(written[0]?.[1]).toBe(written[1]?.[1]);
});

test('a scheme that signs nothing is not signed', async () => {
    for (const vendor of ['gitlab_token', 'google_ads', 'matrix_appservice'] as const) {
        expect(await refused(sign(vendor, shared, outgoing()))).toBe('presented');
    }
});

test('a text encoding writes no signature', async () => {
    const scheme = {
        kind: 'body',
        header: 'x-signature',
        prefix: '',
        hash: 'sha256',
        encoding: 'text',
    } as unknown as Scheme;
    expect(await refused(sign(scheme, shared, outgoing()))).toBe('encoding');
});

test('a key of the wrong kind is refused', async () => {
    const pem = new PrivateKey(Secret.of(PRIVATE_PEM));
    expect(await refused(sign('github', pem, outgoing()))).toBe('wrong_key');
    expect(await refused(sign('discord', shared, outgoing()))).toBe('wrong_key');
    await expect(sign('discord', pem, outgoing())).resolves.toHaveLength(2);
    expect(
        await refused(sign('standard_webhooks_asymmetric', pem, outgoing({ id: 'msg_1' }))),
    ).toBe('no_key_id');
});

const [BEGIN, END] = ['-----BEGIN PRIVATE KEY-----', '-----END PRIVATE KEY-----'];

test('a private key that cannot be read is refused when it is made', async () => {
    const der = PRIVATE_PEM.split('\n')[1] ?? '';
    for (const pem of [
        '',
        `junk\n${PRIVATE_PEM}`,
        `${PRIVATE_PEM}\n${PRIVATE_PEM}`,
        PRIVATE_PEM.replace(der, `${der}!`),
        PRIVATE_PEM.replace(der, ''),
        PRIVATE_PEM.replace(der, 'AAAA'),
        // The same bytes, written with a bit set that the padding drops.
        PRIVATE_PEM.replace(der, `${der}AB==`),
        `${BEGIN}\n${END}\n${END}`,
        PRIVATE_PEM.replaceAll('PRIVATE KEY', 'RSA PRIVATE KEY'),
    ]) {
        expect(() => new PrivateKey(Secret.named('SIGNING_KEY', pem)), pem).toThrow(
            expect.objectContaining({ secretName: 'SIGNING_KEY' }),
        );
        expect(() => new PrivateKey(Secret.of(pem)), pem).toThrow(KeyError);
    }
    const spaced = new PrivateKey(Secret.of(`\n  ${PRIVATE_PEM.replace('\n', '\n\t')}\r\n`));
    await expect(sign('discord', spaced, outgoing())).resolves.toHaveLength(2);
    expect(() => new PrivateKey(PRIVATE_PEM as unknown as Secret)).toThrow(
        new TypeError('a private key is held as a Secret'),
    );
    // What is not made as a private key is no key of one, whatever it holds.
    const plain = { pem: Secret.of(PRIVATE_PEM) } as unknown as PrivateKey;
    expect(await refused(sign('discord', plain, outgoing()))).toBe('wrong_key');
    // A key of another kind is read, and is refused when it signs, as the Rust crate refuses it.
    const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
        'sign',
    ]);
    const ec = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
    const other = `${BEGIN}\n${Buffer.from(ec).toString('base64')}\n${END}\n`;
    const key = new PrivateKey(Secret.of(other));
    expect(await refused(sign('discord', key, outgoing()))).toBe('unusable_key');
});

test('a key the scheme cannot read is refused', async () => {
    for (const secret of ['', 'whsec_not base64!']) {
        const key = { secret: Secret.of(secret) };
        expect(
            await refused(sign('standard_webhooks', key, outgoing({ id: 'msg_1' }))),
            secret,
        ).toBe('unusable_key');
    }
});

test('an id that cannot be signed is refused', async () => {
    for (const id of [undefined, '', 'a.b']) {
        expect(await refused(sign('standard_webhooks', shared, outgoing({ id })))).toBe('no_id');
    }
    const key = { secret: Secret.of('whsec_c2VjcmV0') };
    const written = await sign('standard_webhooks', key, outgoing({ id: 'msg_1' }));
    expect(written.map(([name]) => name)).toEqual([
        'webhook-signature',
        'webhook-timestamp',
        'webhook-id',
    ]);
});

test('a scheme that signs the address needs it', async () => {
    const form = new TextEncoder().encode('a=1');
    expect(await refused(sign('twilio', shared, { body: form, at }))).toBe('unaddressed');
    // The address HubSpot signs is the decoded one, beside the method.
    expect(await refused(sign('hubspot', shared, { body, at }))).toBe('unaddressed');
    const unsent = { headers: [], body, keys: [shared], clock: new StoppedClock(at) };
    await expect(verify('hubspot', unsent)).rejects.toMatchObject({ kind: 'unaddressed' });
    const sent = { method: 'POST', url: 'https://hooks.example/sms' };
    const written = await sign('twilio', shared, { body: form, at, sent });
    await expect(
        verify('twilio', {
            headers: written,
            body: form,
            keys: [shared],
            clock: new StoppedClock(at),
            sent,
        }),
    ).resolves.toMatchObject({ proof: 'signed' });
});

test('a twilio key with an id is named and signs with SHA-256', async () => {
    const key = { secret: Secret.of(SECRET), id: 'webhooks_sharedkey_1' };
    const form = new TextEncoder().encode('a=1');
    const sent = { method: 'POST', url: 'https://hooks.example/sms' };
    const written = await sign('twilio', key, { body: form, at, sent });
    expect(written[1]).toEqual([
        'x-twilio-webhooks-signature-settings',
        'key=webhooks_sharedkey_1,algorithm=HMAC_SHA256',
    ]);
    await expect(
        verify('twilio', {
            headers: written,
            body: form,
            keys: [key],
            clock: new StoppedClock(at),
            sent,
        }),
    ).resolves.toMatchObject({ proof: 'signed' });
});

test('a time before 1970 is written by no scheme', async () => {
    const before = new Date(-1000);
    expect(await refused(sign('stripe', shared, { body, at: before }))).toBe('time');
    expect(await refused(sign('hubspot', shared, { body, at: before }))).toBe('time');
    expect(await refused(sign('stripe', shared, { body, at: new Date(Number.NaN) }))).toBe('time');
    await expect(sign('github', shared, { body, at: before })).resolves.toHaveLength(1);
    // 1970 itself is written.
    const [[, stamp] = []] = await sign('stripe', shared, { body, at: new Date(0) });
    expect(stamp).toMatch(/^t=0,v1=/u);
    // However little of a second a time is short of 1970.
    for (const short of [-500, -1]) {
        expect(await refused(sign('stripe', shared, { body, at: new Date(short) }))).toBe('time');
    }
    const sent = { method: 'POST', url: 'https://a.example/' };
    const written = await sign('hubspot', shared, { body, at, sent });
    expect(written[1]?.[1]).toBe('1800000000000');
});

test('each refusal to sign has a kind and a sentence', () => {
    expect(new Set(UNSIGNED_KINDS).size).toBe(10);
    for (const kind of UNSIGNED_KINDS) {
        const unsigned = new Unsigned(kind);
        expect(unsigned.kind).toBe(kind);
        expect(unsigned.name).toBe('Unsigned');
        expect(unsigned.message).not.toBe('');
    }
});

test('a body that is no bytes is refused for what it is', async () => {
    const given = { body: '{}' as unknown as Uint8Array, at };
    await expect(sign('github', shared, given)).rejects.toThrow(
        new TypeError('a delivery is signed over the bytes of its body'),
    );
});

test('a refusal shows no key', () => {
    let thrown: unknown;
    try {
        new PrivateKey(Secret.of(`${PRIVATE_PEM}junk`));
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toBeInstanceOf(KeyError);
    expect(String(thrown)).not.toContain('PRIVATE');
    expect(JSON.stringify(thrown)).not.toContain('PRIVATE');
});

test('a key the platform refuses to sign with is refused', async () => {
    const key = new PrivateKey(Secret.of(PRIVATE_PEM));
    vi.spyOn(crypto.subtle, 'importKey').mockRejectedValueOnce(new Error('no key'));
    expect(await refused(sign('discord', key, outgoing()))).toBe('unusable_key');
});
