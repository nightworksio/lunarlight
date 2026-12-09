import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { beforeAll, expect, test, vi } from 'vitest';

import { type IdTokenCheck, IdToken, Refused, checkIdToken, once } from '../src/index.ts';
import { matches, rulesOf } from '../src/id-token.ts';

const RSA = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
const ISSUER = 'https://token.actions.example';
const AUDIENCE = 'https://hooks.example';
const now = new Date('2027-01-15T08:00:00Z');
const NOW = now.getTime() / 1000;

const base = {
    iss: ISSUER,
    sub: 'repo:org/plugin:ref:refs/heads/main',
    aud: AUDIENCE,
    iat: NOW - 10,
    nbf: NOW - 10,
    exp: NOW + 300,
    repository: 'org/plugin',
    repository_id: 42,
    ref_protected: true,
    steps: ['a'],
    ratio: 1.5,
};

let ed: CryptoKeyPair;
let rsa: CryptoKeyPair;
let edKey: Record<string, unknown>;
let rsaKey: Record<string, unknown>;

beforeAll(async () => {
    ed = await crypto.subtle.generateKey('Ed25519', true, ['sign', 'verify']);
    const { x } = await crypto.subtle.exportKey('jwk', ed.publicKey);
    edKey = { kty: 'OKP', crv: 'Ed25519', x, kid: 'ed' };
    rsa = await crypto.subtle.generateKey(
        { ...RSA, modulusLength: 2048, publicExponent: Uint8Array.of(1, 0, 1) },
        true,
        ['sign', 'verify'],
    );
    const { n, e } = await crypto.subtle.exportKey('jwk', rsa.publicKey);
    rsaKey = { kty: 'RSA', n, e, kid: 'rsa' };
});

const part = (value: unknown) =>
    Buffer.from(typeof value === 'string' ? value : JSON.stringify(value)).toString('base64url');

/** A token of the claims of `base` and `claims`: a claim given as `undefined` is left out. */
async function signed(
    claims: object = {},
    head: object = { alg: 'EdDSA', kid: 'ed' },
    by: 'ed' | 'rsa' = 'ed',
): Promise<string> {
    const content = `${part(head)}.${part({ ...base, ...claims })}`;
    const bytes = new TextEncoder().encode(content);
    const signature =
        by === 'ed'
            ? await crypto.subtle.sign('Ed25519', ed.privateKey, bytes)
            : await crypto.subtle.sign(RSA.name, rsa.privateKey, bytes);
    return `${content}.${Buffer.from(signature).toString('base64url')}`;
}

async function check(token: string, more: Partial<IdTokenCheck> = {}): Promise<IdToken> {
    return checkIdToken({
        token: Secret.of(token),
        jwks: { keys: [edKey, rsaKey] },
        now,
        issuers: [ISSUER],
        audiences: [AUDIENCE],
        ...more,
    });
}

/** The kind `token` is refused with under `more`, or `ok`. */
async function kind(token: string | Promise<string>, more: Partial<IdTokenCheck> = {}) {
    return check(await token, more).then(
        () => 'ok',
        (error: unknown) => {
            if (!(error instanceof Refused)) {
                throw error;
            }
            return error.kind;
        },
    );
}

test('a token its issuer signed is taken with what it says', async () => {
    const token = await signed();
    const taken = await check(token);
    expect(taken).toBeInstanceOf(IdToken);
    expect(taken.issuer).toBe(ISSUER);
    expect(taken.subject()).toBe(base.sub);
    expect(taken.claim('repository')).toBe('org/plugin');
    expect(taken.claim('repository_id')).toBe('42');
    expect(taken.claim('ref_protected')).toBe('true');
    expect(taken.claim('steps')).toBeUndefined();
    expect(taken.claim('ratio')).toBeUndefined();
    expect(taken.claim('absent')).toBeUndefined();
    expect(taken.claim('constructor')).toBeUndefined();
    const content = new TextEncoder().encode(token.slice(0, token.lastIndexOf('.')));
    const digest = Buffer.from(await crypto.subtle.digest('SHA-256', content)).toString('hex');
    expect(taken.verified).toEqual({
        proof: 'presented',
        id: `openid:${digest}`,
        until: new Date((NOW + 360) * 1000),
    });
    expect(await kind(signed({}, { alg: 'RS256', kid: 'rsa' }, 'rsa'))).toBe('ok');
});

test('nothing a token says of whom is shown', async () => {
    const taken = await check(await signed());
    for (const shown of [
        JSON.stringify(taken),
        String(taken),
        inspect(taken, { showHidden: true }),
    ]) {
        expect(shown).toContain(ISSUER);
        expect(shown).not.toContain('org/plugin');
        expect(shown).not.toContain('refs/heads');
    }
    expect(JSON.parse(JSON.stringify(taken))).toMatchObject({ subject: '[REDACTED]' });
    expect(Object.keys(taken)).toEqual(['issuer', 'verified']);
});

test('a token not in its form is malformed', async () => {
    const token = await signed();
    const [head = '', claims = '', signature = ''] = token.split('.');
    for (const text of [
        '',
        'plain',
        `${head}.${claims}`,
        `${token}.${signature}`,
        `!!.${claims}.${signature}`,
        `${head}.!!.${signature}`,
        `${part('not json')}.${claims}.${signature}`,
        `${part(['alg', 'EdDSA'])}.${claims}.${signature}`,
        `${head}.${part('"claims"')}.${signature}`,
        `${head}.${part('null')}.${signature}`,
        `${head}.${claims}.!!`,
        `${token}=`,
        // A signature longer than any algorithm makes, told once the key is found.
        `${head}.${claims}.${Buffer.alloc(1025, 7).toString('base64url')}`,
    ]) {
        const refused = await check(text).catch((error: unknown) => error);
        expect(refused, text).toMatchObject({ kind: 'malformed' });
        expect((refused as Error).message).toContain('id_token');
    }
});

test('a token is read up to its most bytes, counted in UTF-8', async () => {
    const start = `${part({ alg: 'none' })}.${part({})}.`;
    const longest = start + 'A'.repeat(16 * 1024 - start.length);
    expect(await kind(longest)).toBe('algorithm');
    expect(await kind(`${longest}A`)).toBe('malformed');
    // Four bytes, two characters: past the most bytes, and short of the most characters.
    expect(await kind(`${start}${'A'.repeat(16 * 1024 - start.length - 3)}😀`)).toBe('malformed');
});

test('a token chooses no algorithm that is not accepted', async () => {
    for (const head of [
        { alg: 'none', kid: 'ed' },
        { alg: 'HS256', kid: 'ed' },
        { alg: 'eddsa', kid: 'ed' },
        { kid: 'ed' },
        { alg: 'EdDSA', kid: 'ed', crit: ['exp'] },
        { alg: 'EdDSA', kid: 'ed', crit: null },
    ]) {
        expect(await kind(signed({}, head)), JSON.stringify(head)).toBe('algorithm');
    }
    expect(await kind(signed(), { algorithms: ['RsaPkcs1Sha256'] })).toBe('algorithm');
    expect(await kind(signed(), { algorithms: ['Ed25519'] })).toBe('ok');
});

test('a key is the one the token names, or else the only one', async () => {
    const unnamed = await signed({}, { alg: 'EdDSA' });
    expect(await kind(unnamed, { jwks: { keys: [edKey] } })).toBe('ok');
    expect(await kind(unnamed)).toBe('unknown_key');
    expect(await kind(unnamed, { jwks: { keys: [] } })).toBe('unknown_key');
    expect(await kind(signed({}, { alg: 'EdDSA', kid: 'other' }))).toBe('unknown_key');
    expect(await kind(unnamed, { jwks: { keys: [rsaKey] } })).toBe('algorithm');
    for (const jwks of [{}, [], null, undefined, { keys: {} }]) {
        expect(await kind(unnamed, { jwks })).toBe('unusable_key');
    }
});

test('a key is of the type the algorithm is checked with', async () => {
    const token = await signed();
    const keyed = (changes: object) => kind(token, { jwks: { keys: [{ ...edKey, ...changes }] } });
    for (const changes of [{ alg: 'RS256' }, { use: 'enc' }]) {
        expect(await keyed(changes), JSON.stringify(changes)).toBe('algorithm');
    }
    // A key that is not read is passed over, and a token that names it names one that cannot be
    // used.
    for (const changes of [{ kty: 'RSA' }, { kty: 'EC' }, { crv: 'X25519' }, { crv: undefined }]) {
        expect(await keyed(changes), JSON.stringify(changes)).toBe('unusable_key');
    }
    expect(await keyed({ alg: 'EdDSA', use: 'sig' })).toBe('ok');
    for (const changes of [
        { x: 'AAAA' },
        { x: '!!' },
        { x: 1 },
        { x: undefined },
        { x: Buffer.alloc(33, 1).toString('base64url') },
    ]) {
        expect(await keyed(changes), JSON.stringify(changes)).toBe('unusable_key');
    }
    const rsaToken = await signed({}, { alg: 'RS256', kid: 'rsa' }, 'rsa');
    expect(await kind(rsaToken, { jwks: { keys: [{ ...rsaKey, n: 'AQAB' }] } })).toBe(
        'unusable_key',
    );
    expect(await kind(signed({}, { alg: 'RS256', kid: 'ed' }, 'rsa'))).toBe('algorithm');
});

test('a signature that does not hold is wrong', async () => {
    const token = await signed();
    const content = token.slice(0, token.lastIndexOf('.'));
    const signature = Buffer.from(token.slice(token.lastIndexOf('.') + 1), 'base64url');
    signature[0] = (signature[0] ?? 0) ^ 1;
    const other = `${part({ alg: 'EdDSA', kid: 'ed' })}.${part({ ...base, sub: 'else' })}`;
    const rsaToken = await signed({}, { alg: 'RS256', kid: 'rsa' }, 'rsa');
    const rsaContent = rsaToken.slice(0, rsaToken.lastIndexOf('.'));
    for (const text of [
        `${content}.${signature.toString('base64url')}`,
        `${content}.${signature.subarray(0, 63).toString('base64url')}`,
        `${other}.${token.slice(token.lastIndexOf('.') + 1)}`,
        `${content}.`,
        `${rsaContent}.${signature.toString('base64url')}`,
        `${rsaContent}.`,
    ]) {
        expect(await kind(text), text).toBe('wrong_signature');
    }
});

test('a token of another issuer is refused, and one of the issuer by another name taken', async () => {
    for (const iss of ['https://evil.example', undefined, 1]) {
        expect(await kind(signed({ iss }))).toBe('wrong_issuer');
    }
    const other = signed({ iss: 'https://other.example' });
    expect(await kind(other, { issuers: [ISSUER, 'https://other.example'] })).toBe('ok');
});

test('a token about nobody is no ID token', async () => {
    for (const sub of [undefined, '', 42]) {
        expect(await kind(signed({ sub }))).toBe('malformed');
    }
});

test('a token is for audiences accepted here and no other', async () => {
    const second = 'https://second.example';
    const both = { audiences: [AUDIENCE, second] };
    const party = { party: 'android' };
    for (const [changes, more, expected] of [
        [{ aud: [AUDIENCE] }, {}, 'ok'],
        [{ aud: second }, both, 'ok'],
        [{ aud: undefined }, {}, 'wrong_audience'],
        [{ aud: null }, {}, 'wrong_audience'],
        [{ aud: 1 }, {}, 'wrong_audience'],
        [{ aud: [] }, {}, 'wrong_audience'],
        [{ aud: [AUDIENCE, 1] }, {}, 'wrong_audience'],
        [{ aud: 'https://other.example' }, {}, 'wrong_audience'],
        [{ aud: [AUDIENCE, second], azp: AUDIENCE }, {}, 'wrong_audience'],
        [{ aud: [AUDIENCE, second], azp: AUDIENCE }, both, 'ok'],
        [{ aud: [AUDIENCE, second] }, both, 'wrong_audience'],
        [{ azp: AUDIENCE }, {}, 'ok'],
        [{ azp: second }, {}, 'wrong_audience'],
        [{ azp: 1 }, {}, 'wrong_audience'],
        [{ azp: null }, {}, 'wrong_audience'],
        [{ azp: 'android' }, party, 'ok'],
        [{ azp: AUDIENCE }, party, 'wrong_audience'],
        [{}, party, 'wrong_audience'],
        [{ azp: 1 }, party, 'wrong_audience'],
    ] as const) {
        const answer = await kind(signed(changes), more);
        expect(answer, JSON.stringify([changes, more])).toBe(expected);
    }
});

test('a token holds from when it is issued until it expires, give or take the leeway', async () => {
    const long = { lifetime: 3600 };
    const exact = { leeway: 0 };
    for (const [changes, more, accepted] of [
        [{ exp: undefined }, {}, false],
        [{ iat: undefined }, {}, false],
        [{ nbf: undefined }, {}, true],
        [{ exp: String(NOW + 300) }, {}, false],
        [{ exp: NOW - 60 }, {}, false],
        [{ exp: NOW - 59, iat: NOW - 100 }, {}, true],
        [{ iat: NOW + 61 }, {}, false],
        [{ iat: NOW + 60, nbf: NOW }, {}, true],
        [{ nbf: NOW + 61 }, {}, false],
        [{ nbf: NOW + 60 }, {}, true],
        [{ nbf: 'now' }, {}, false],
        [{ nbf: null }, {}, false],
        [{ nbf: 1.5 }, {}, false],
        [{ exp: NOW + 10, iat: NOW + 11 }, {}, false],
        [{ exp: NOW + 10, iat: NOW + 10 }, {}, true],
        [{ iat: NOW - 10, exp: NOW + 3590 }, long, true],
        [{ iat: NOW - 10, exp: NOW + 3591 }, long, false],
        [{ exp: NOW }, exact, false],
        [{ exp: NOW + 1 }, exact, true],
        [{ iat: NOW + 1 }, exact, false],
        [{ nbf: NOW + 1 }, exact, false],
        [{ exp: 2 ** 53 }, {}, false],
    ] as const) {
        const answer = await kind(signed(changes), more);
        expect(answer, JSON.stringify(changes)).toBe(accepted ? 'ok' : 'outside_tolerance');
    }
    expect(await kind(signed(), { now: new Date(Number.NaN) })).toBe('outside_tolerance');
});

test('a token accepted past the last instant there is is accepted until then', async () => {
    const last = new Date('9999-12-30T22:00:00.999Z');
    const at = last.getTime() / 1000;
    for (const [exp, until] of [
        [2 ** 53 - 1, last],
        [400_000_000_000, last],
        // With the leeway of a minute, the last second that is still before the last instant.
        [Math.floor(at) - 60, new Date((Math.floor(at) - 60 + 60) * 1000)],
        [Math.floor(at) - 59, last],
    ] as const) {
        const far = await check(await signed({ exp }));
        expect(far.verified.until, String(exp)).toEqual(until);
    }
});

test('a clock outside the years there are reads as the earliest of them', async () => {
    const first = Date.parse('-009999-01-02T01:59:59Z') / 1000;
    // A token of the year 20000 is not valid in that year, which no clock names.
    const far = 569_000_000_000;
    const later = signed({ iat: far, nbf: undefined, exp: far + 300 });
    expect(await kind(later, { now: new Date(far * 1000) })).toBe('outside_tolerance');
    // One issued at the earliest instant is valid then, and that is when such a clock reads.
    const earliest = signed({ iat: first, nbf: undefined, exp: first + 300 });
    for (const at of [first * 1000, first * 1000 - 1, far * 1000, Number.NaN, -8.64e15]) {
        expect(await kind(earliest, { now: new Date(at) }), String(at)).toBe('ok');
    }
    expect(await kind(earliest, { now: new Date((first + 361) * 1000) })).toBe('outside_tolerance');
    // The last instant is itself a time, and so is the one after the earliest.
    const last = Math.floor(Date.parse('9999-12-30T22:00:00.999Z') / 1000);
    const latest = signed({ iat: last, nbf: undefined, exp: last + 300 });
    expect(await kind(latest, { now: new Date('9999-12-30T22:00:00.999Z') })).toBe('ok');
    expect(await kind(latest, { now: new Date('9999-12-30T22:00:01.000Z') })).toBe(
        'outside_tolerance',
    );
});

test('before 1970 a clock drops the part of a second it has, toward 1970', async () => {
    const exact = { leeway: 0 };
    // Half a second before 1970 is the second 0, in which a token that expires at 0 has expired.
    const expired = signed({ iat: -100, nbf: undefined, exp: 0 });
    expect(await kind(expired, { ...exact, now: new Date(-500) })).toBe('outside_tolerance');
    expect(await kind(expired, { ...exact, now: new Date(-1000) })).toBe('ok');
    // A second and a half before it is the second -1, in which a token issued at -1 is issued.
    const issued = signed({ iat: -1, nbf: undefined, exp: 100 });
    expect(await kind(issued, { ...exact, now: new Date(-1500) })).toBe('ok');
    expect(await kind(issued, { ...exact, now: new Date(-2000) })).toBe('outside_tolerance');
    // After 1970 it is the second that has begun.
    const begun = signed({ iat: 1, nbf: undefined, exp: 100 });
    expect(await kind(begun, { ...exact, now: new Date(1999) })).toBe('ok');
    expect(await kind(begun, { ...exact, now: new Date(999) })).toBe('outside_tolerance');
});

test('a sign-in is accepted for as long as its max age and the leeway', async () => {
    const recent = { maxAge: 600 };
    for (const [auth_time, accepted] of [
        [undefined, false],
        ['then', false],
        [NOW - 660, true],
        [NOW - 661, false],
        [NOW, true],
    ] as const) {
        const answer = await kind(signed({ auth_time }), recent);
        expect(answer, String(auth_time)).toBe(accepted ? 'ok' : 'stale_sign_in');
    }
    expect(await kind(signed({ auth_time: 0 }))).toBe('ok');
});

test('a nonce that is asked for has to be the one', async () => {
    const asked = { nonce: 'n-0S6_WzA2Mj' };
    for (const [nonce, accepted] of [
        ['n-0S6_WzA2Mj', true],
        ['n-0S6_WzA2Mk', false],
        ['n-0S6_WzA2Mj2', false],
        ['', false],
        [1, false],
        [undefined, false],
    ] as const) {
        const answer = await kind(signed({ nonce }), asked);
        expect(answer, String(nonce)).toBe(accepted ? 'ok' : 'wrong_nonce');
    }
    expect(await kind(signed({ nonce: '' }), { nonce: '' })).toBe('ok');
    expect(await kind(signed({ nonce: 'any' }))).toBe('ok');
});

test('a claim has to match its pattern, and the first by name that does not is named', async () => {
    const token = await signed();
    const wrong = async (claims: Record<string, string>) => {
        const refused = await check(token, { claims }).catch((error: unknown) => error);
        return refused instanceof Refused ? [refused.kind, refused.message] : ['ok'];
    };
    expect(await wrong({ repository: 'org/*' })).toEqual(['ok']);
    expect(await wrong({ repository_id: '4?', ref_protected: 'true' })).toEqual(['ok']);
    for (const [claims, name] of [
        [{ repository: 'org' }, 'repository'],
        [{ repository: 'other/*' }, 'repository'],
        [{ ref_protected: 'false' }, 'ref_protected'],
        [{ steps: '*' }, 'steps'],
        [{ ratio: '*' }, 'ratio'],
        [{ absent: '*' }, 'absent'],
        [{ zz: 'x', repository: 'x', aa: 'x' }, 'aa'],
        [{ é: 'x', z: 'x' }, 'z'],
        [{ ab: 'x', a: 'x' }, 'a'],
        [{ a: 'x', ab: 'x' }, 'a'],
    ] as const) {
        const [kind, message] = await wrong(claims);
        expect(kind, JSON.stringify(claims)).toBe('wrong_claim');
        expect(message).toBe(`the token carries no accepted value of the claim ${name}`);
    }
});

test('what a token says is held to the rules in their order', async () => {
    const all = { maxAge: 1, nonce: 'n', claims: { repository: 'x' } };
    const every = { iss: 'x', sub: '', aud: 'x', exp: 0 };
    const fixed = [
        [{}, 'wrong_issuer'],
        [{ iss: ISSUER }, 'malformed'],
        [{ sub: 's' }, 'wrong_audience'],
        [{ aud: AUDIENCE }, 'outside_tolerance'],
        [{ exp: NOW + 300 }, 'stale_sign_in'],
        [{ auth_time: NOW }, 'wrong_nonce'],
        [{ nonce: 'n' }, 'wrong_claim'],
    ] as const;
    let claims: Record<string, unknown> = every;
    for (const [fix, expected] of fixed) {
        claims = { ...claims, ...fix };
        expect(await kind(signed(claims), all), JSON.stringify(fix)).toBe(expected);
    }
});

test('a check that is printed shows its token redacted', () => {
    const check: IdTokenCheck = {
        token: Secret.named('ID_TOKEN', 'eyJ.the-token.sig'),
        jwks: null,
        now,
        issuers: [ISSUER],
        audiences: [AUDIENCE],
    };
    for (const shown of [JSON.stringify(check), inspect(check, { showHidden: true, depth: 9 })]) {
        expect(shown).not.toContain('the-token');
        expect(shown).toContain('[REDACTED:ID_TOKEN]');
    }
});

test('rules that cannot be read are a TypeError', () => {
    const rules = {
        token: Secret.of(''),
        jwks: null,
        now,
        issuers: [ISSUER],
        audiences: [AUDIENCE],
    };
    for (const wrong of [
        { issuers: [] },
        { audiences: [] },
        { issuers: [1] },
        { audiences: 'one' },
        { algorithms: ['none'] },
        { leeway: -1 },
        { leeway: 1.5 },
        { maxAge: Number.NaN },
        { lifetime: 2 ** 53 },
        { claims: { repository: 1 } },
    ]) {
        expect(
            () => rulesOf({ ...rules, ...wrong } as IdTokenCheck),
            JSON.stringify(wrong),
        ).toThrow(TypeError);
    }
    expect(rulesOf(rules)).toEqual({
        issuers: [ISSUER],
        audiences: [AUDIENCE],
        party: undefined,
        nonce: undefined,
        algorithms: ['RsaPkcs1Sha256', 'Ed25519'],
        leeway: 60,
        maxAge: undefined,
        lifetime: undefined,
        claims: [],
    });
    expect(rulesOf({ ...rules, leeway: 0, maxAge: 0, lifetime: 0 })).toMatchObject({
        leeway: 0,
        maxAge: 0,
        lifetime: 0,
    });
});

test('a pattern stays within each part and case counts', () => {
    for (const [pattern, claim, matched] of [
        ['org/*', 'org/x', true],
        ['org/*', 'org/', true],
        ['org/*', 'org/a/b', false],
        ['org/*', 'org-evil/x', false],
        ['org/*', 'Org/x', false],
        ['org/*', 'org', false],
        ['refs/heads/main', 'refs/heads/main', true],
        ['refs/heads/main', 'refs/heads/main2', false],
        ['refs/tags/v?.*', 'refs/tags/v1.2', true],
        ['refs/tags/v?.*', 'refs/tags/v12.2', false],
        ['*', 'a/b', false],
        ['*/*', 'a/b', true],
        ['', '', true],
        ['', '1', false],
        ['**', '', true],
        ['*a*', 'aa', true],
        ['*a*', 'bbb', false],
        ['?', 'é', true],
        ['?', '😀', true],
        ['??', '😀', false],
        ['a?c', 'ac', false],
        ['*-alpine', '2.11.7-alpine3', false],
    ] as const) {
        expect(matches(pattern, claim), `${pattern} ${claim}`).toBe(matched);
    }
    expect(matches('*a'.repeat(512), 'a'.repeat(511))).toBe(false);
});

test('a token taken once is refused the second time', async () => {
    const taken = await check(await signed());
    const seen = new Set<string>();
    const store = {
        insert: (id: string) => Promise.resolve(!seen.has(id) && Boolean(seen.add(id))),
    };
    expect(await once(taken.verified, store, now)).toBe(taken.verified);
    await expect(once(taken.verified, store, now)).rejects.toMatchObject({ kind: 'replayed' });
});

test('a signature the platform throws on is wrong', async () => {
    const token = await signed({}, { alg: 'RS256', kid: 'rsa' }, 'rsa');
    vi.spyOn(crypto.subtle, 'verify').mockRejectedValueOnce(new Error('no signature'));
    expect(await kind(token)).toBe('wrong_signature');
});
