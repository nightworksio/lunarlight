import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { PublicKey } from '@nightworksio/lunarlight-crypto';
import * as openid from '@nightworksio/lunarlight-openid';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Refused, type TokenDelivery, verifyToken } from '../src/index.ts';
import { SKEW } from '../src/openid.ts';
import { asDelivery, delivered } from '../src/refused.ts';

const RSA = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
const now = new Date('2027-01-15T08:00:00Z');
const second = now.getTime() / 1000;
const claims = {
    iss: 'accounts.google.com',
    aud: 'push',
    email: 'push@example.com',
    email_verified: true,
    iat: second,
    exp: second + 60,
};

let pair: CryptoKeyPair;
let key: object;

beforeAll(async () => {
    pair = await crypto.subtle.generateKey(
        { ...RSA, modulusLength: 2048, publicExponent: Uint8Array.of(1, 0, 1) },
        true,
        ['sign', 'verify'],
    );
    const { kty, n, e } = await crypto.subtle.exportKey('jwk', pair.publicKey);
    key = { kty, n, e, kid: 'one' };
});

afterEach(() => {
    vi.restoreAllMocks();
});

async function delivery(
    given: object = {},
    more: Partial<TokenDelivery> = {},
    head: object = { kid: 'one' },
): Promise<TokenDelivery & { headers: Headers }> {
    const part = (value: object) => Buffer.from(JSON.stringify(value)).toString('base64url');
    const signed = `${part({ alg: 'RS256', ...head })}.${part({ ...claims, ...given })}`;
    const content = new TextEncoder().encode(signed);
    const signature = await crypto.subtle.sign(RSA.name, pair.privateKey, content);
    const token = `${signed}.${Buffer.from(signature).toString('base64url')}`;
    return {
        clock: new StoppedClock(now),
        jwks: { keys: [key] },
        audience: 'push',
        email: 'push@example.com',
        ...more,
        headers: new Headers({ authorization: `Bearer ${token}` }),
    };
}

test('a token proves who sent a delivery and not what it says', async () => {
    const proven = {
        scheme: 'openid',
        proof: 'presented',
        id: null,
        until: null,
        key: null,
        digest: null,
    };
    expect(await verifyToken(await delivery())).toEqual(proven);
    const given = await delivery({ iss: 'ours' }, { issuers: ['ours'] });
    expect(await verifyToken(given)).toEqual(proven);
});

test('a token is of three parts, each of which has one spelling', async () => {
    const given = await delivery();
    const token = given.headers.get('authorization') ?? '';
    const [head = '', claims = '', signature = ''] = token.split('.');
    for (const other of [
        ...['=', '==', '+', '/', '*', '.x'].map((more) => token + more),
        `${head}*.${claims}.${signature}`,
        `${head}.*.${signature}`,
    ]) {
        const headers = new Headers({ authorization: other });
        await expect(verifyToken({ ...given, headers })).rejects.toMatchObject({
            kind: 'malformed',
        });
    }
});

test('a token is read while its authorization is up to a length', async () => {
    const sized = async (size: number, kid: string) => {
        const given = await delivery({ more: 'x'.repeat(size) }, {}, { kid: 'one', kid2: kid });
        return { given, length: (given.headers.get('authorization') ?? '').length };
    };
    const { length } = await sized(0, '');
    const most = 16 * 1024;
    const lengths = new Set<number>();
    for (let size = Math.floor(((most - length) * 3) / 4) - 4; lengths.size < 12; size++) {
        for (const kid of ['', 'a', 'ab']) {
            const { given, length } = await sized(size, kid);
            lengths.add(length);
            const answer = verifyToken(given);
            await (length > most
                ? expect(answer).rejects.toMatchObject({ kind: 'malformed' })
                : expect(answer).resolves.toBeDefined());
        }
    }
    expect(lengths).toContain(most);
    expect(Math.max(...lengths)).toBeGreaterThan(most);
});

test('a token and a key that name no id do not belong together', async () => {
    const jwks = { keys: [{ ...key, kid: undefined }] };
    await expect(verifyToken(await delivery({}, { jwks }, {}))).rejects.toMatchObject({
        kind: 'unknown_key',
    });
});

test('an issuer is one of those that were given', async () => {
    for (const given of [
        await delivery({ iss: 'ours' }),
        await delivery({}, { issuers: ['ours'] }),
        await delivery({ iss: undefined }),
    ]) {
        await expect(verifyToken(given)).rejects.toMatchObject({ kind: 'wrong_issuer' });
    }
});

test('a setting that is missing is not a claim that is missing', async () => {
    const nothing = undefined as unknown as string;
    await expect(
        verifyToken(await delivery({ aud: undefined }, { audience: nothing })),
    ).rejects.toMatchObject({ kind: 'wrong_audience' });
    await expect(
        verifyToken(await delivery({ email: undefined }, { email: nothing })),
    ).rejects.toMatchObject({ kind: 'wrong_account' });
});

test('a clock that does not know the time accepts no token', async () => {
    const given = await delivery({}, { clock: new StoppedClock(new Date('soon')) });
    await expect(verifyToken(given)).rejects.toMatchObject({ kind: 'outside_tolerance' });
    for (const exp of [String(second + 60), second + 60.5, null]) {
        await expect(verifyToken(await delivery({ exp }))).rejects.toMatchObject({
            kind: 'outside_tolerance',
        });
    }
});

test('a clock reads within the years there are, and in whole seconds', async () => {
    const first = Date.parse('-009999-01-02T01:59:59Z');
    // Every token is issued from 1970, ahead of the earliest instant, which a clock outside the
    // years there are reads; and a time before 1970 is no time.
    const since = { iat: 0, exp: 2 ** 40 };
    await expect(
        verifyToken(await delivery(since, { clock: new StoppedClock(new Date(0)) })),
    ).resolves.toBeDefined();
    for (const at of [first, 569e15, Number.NaN]) {
        const given = await delivery(since, { clock: new StoppedClock(new Date(at)) });
        await expect(verifyToken(given)).rejects.toMatchObject({ timing: 'issued_ahead' });
    }
    const before = await delivery(
        { iat: -1, exp: 2 ** 40 },
        { clock: new StoppedClock(new Date(0)) },
    );
    await expect(verifyToken(before)).rejects.toMatchObject({ timing: 'not_whole' });
    // Before 1970 too a moment is the whole second it is in, rounded down: -60 seconds is a
    // token issued at 0 within a minute, and -60.5 seconds is the second -61, which is not.
    const early = { iat: 0, exp: 60 };
    await expect(
        verifyToken(await delivery(early, { clock: new StoppedClock(new Date(-60_000)) })),
    ).resolves.toBeDefined();
    await expect(
        verifyToken(await delivery(early, { clock: new StoppedClock(new Date(-60_500)) })),
    ).rejects.toMatchObject({ kind: 'outside_tolerance', timing: 'issued_ahead' });
});

test('a set of keys that is none is unusable', async () => {
    for (const jwks of [undefined, null, 'keys', { keys: {} }]) {
        await expect(verifyToken(await delivery({}, { jwks }))).rejects.toMatchObject({
            kind: 'unusable_key',
        });
    }
});

test('a key is one that cannot be forged and that any runtime takes', async () => {
    const tried = vi.spyOn(crypto.subtle, 'importKey');
    const long = Buffer.alloc(1025, 255).toString('base64url');
    for (const more of [
        { e: 'AQ' },
        { e: 'AAE' },
        { e: 'A' },
        { e: '' },
        { n: long },
        { n: '*' },
        { n: undefined },
        { e: undefined },
        { e: '*' },
    ]) {
        const jwks = { keys: [{ ...key, ...more }] };
        await expect(
            verifyToken(await delivery({}, { jwks })),
            JSON.stringify(more),
        ).rejects.toMatchObject({
            kind: 'unusable_key',
        });
    }
    expect(tried).not.toHaveBeenCalled();
    // The smallest and the largest exponent are tried, past them and an even one none, and zeros in
    // front count for nothing.
    for (const [e, tries] of [
        ['Aw', 1],
        ['Ag', 0],
        ['Af____8', 1],
        ['AAAAAAAB', 0],
        ['AgAAAAA', 0],
    ] as const) {
        tried.mockClear();
        const jwks = { keys: [{ ...key, e }] };
        // Whether a runtime takes what is tried is its own matter: the signature is no key's.
        await expect(verifyToken(await delivery({}, { jwks }))).rejects.toBeInstanceOf(Refused);
        expect(tried.mock.calls.length, e).toBe(tries);
    }
    // The exponent of the key that signed, with a zero in front.
    const padded = { keys: [{ ...key, e: 'AAEAAQ' }] };
    await expect(verifyToken(await delivery({}, { jwks: padded }))).resolves.toMatchObject({
        proof: 'presented',
    });
    tried.mockClear();
    // As long as it may be, and a key that nothing here was signed with.
    const n = Buffer.alloc(1024, 255).toString('base64url');
    await expect(
        verifyToken(await delivery({}, { jwks: { keys: [{ ...key, n }] } })),
    ).rejects.toMatchObject({ kind: 'wrong_signature' });
    const spki = PublicKey.rsa(new Uint8Array(1024).fill(255), Uint8Array.of(1, 0, 1)).toSpki();
    expect(tried).toHaveBeenCalledWith(
        'spki',
        spki,
        { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
        false,
        ['verify'],
    );
    tried.mockRejectedValue(new Error('no key'));
    await expect(verifyToken(await delivery())).rejects.toMatchObject({ kind: 'unusable_key' });
});

test('a refusal of openid is the delivery’s of the same kind, and anything else stays', () => {
    const late = asDelivery(new openid.Refused('outside_tolerance', undefined, 'not_whole'));
    expect(late).toBeInstanceOf(Refused);
    expect(late).toEqual(new Refused('outside_tolerance', undefined, 'not_whole'));
    expect((late as Refused).message).toBe(
        "the delivery's time is not accepted: it says a time that is not a whole number of seconds from 1970",
    );
    const claimed = asDelivery(new openid.Refused('wrong_claim', 'repository'));
    expect(claimed).toEqual(new Refused('wrong_claim', 'repository'));
    expect(asDelivery(new openid.Refused('unusable_key'))).toEqual(new Refused('unusable_key'));
    const other = new TypeError('no rules');
    expect(asDelivery(other)).toBe(other);
    expect(() =>
        delivered(() => {
            throw new openid.Refused('malformed', 'authorization');
        }),
    ).toThrow(new Refused('malformed', 'authorization'));
    expect(delivered(() => 7)).toBe(7);
});

test('the bounds of a pushed token are the Rust crate’s', () => {
    const rust = tables('webhook');
    expect([openid.MOST_TOKEN_BYTES, openid.FEWEST_RSA_BITS, SKEW]).toEqual([
        rust['MOST_TOKEN_BYTES'],
        rust['FEWEST_RSA_BITS'],
        rust['TOKEN_SKEW'],
    ]);
});
