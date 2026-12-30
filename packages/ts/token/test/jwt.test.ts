// A token is a JWT held to RFC 8725: what is written of one, and which JWT the same key signs is
// refused, by what its header and its claims say.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Compact, Jwk, SharedKey, sign as signed } from '@nightworksio/lunarlight-crypto';
import { sign } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    type Expect,
    Keys,
    MOST_SECOND,
    MOST_TOKEN_BYTES,
    type Mint,
    Signing,
    TokenError,
} from '../src/index.ts';

/** The second the tests mint at: 2027-01-15T08:00:00Z. */
const NOW = 1_800_000_000;
const key = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'TOKEN_KEY'));
const clock = (second = NOW): StoppedClock => new StoppedClock(new Date(second * 1000));
const public_ = Jwk.read(
    '{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}',
).public();
if (public_ === undefined) {
    throw new TypeError('the key has a public half');
}
const keys = Keys.none().hmac('k1', key).ed25519('e1', public_);

const HEADER = { alg: 'HS256', typ: 'invite+jwt', kid: 'k1' };
const CLAIMS = { exp: NOW + 86_400, iat: NOW, jti: 'an id' };

/** The token of `header` and `claims`, whatever they are, signed under the shared key. */
async function made(header: unknown, claims: unknown): Promise<string> {
    const [head, body] = [header, claims].map((part) =>
        utf8(typeof part === 'string' ? part : JSON.stringify(part)),
    ) as [ReturnType<typeof utf8>, ReturnType<typeof utf8>];
    return (await signed(sign, 'HmacSha256', key, head, body)).expose();
}

/** What reading `token` comes to: `read`, or the kind it is refused with. */
async function kind(token: string, expect?: Partial<Expect>, second = NOW): Promise<string> {
    try {
        await keys.read(clock(second), token, { purpose: 'invite', ...expect });
        return 'read';
    } catch (error) {
        return error instanceof TokenError ? error.kind : String(error);
    }
}

/** What a token claiming `more` beside an invite's claims, or in place of them, is read as. */
const claiming = async (more: object, expect?: Partial<Expect>): Promise<string> =>
    kind(await made(HEADER, { ...CLAIMS, ...more }), expect);

async function minted(mint: Partial<Mint>): Promise<string> {
    const asked = { purpose: 'invite', lasts: 60, ...mint };
    const { token } = await Signing.hmac('k1', key).mint(clock(), asked, (into) => {
        into.fill(0);
    });
    return token.expose();
}

test('a token is written as the header and the claims of a JWT, in one order', async () => {
    const bare = Compact.read(await minted({}));
    const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);
    const head = bare.signingInput().split('.')[0] ?? '';
    expect(atob(head)).toBe('{"alg":"HS256","typ":"invite+jwt","kid":"k1"}');
    expect(text(bare.payload())).toBe(
        '{"exp":1800000060,"iat":1800000000,"jti":"AAAAAAAAAAAAAAAAAAAAAA"}',
    );
    const named = Compact.read(await minted({ audience: 'c', subject: 'b', issuer: 'a' }));
    expect(text(named.payload())).toBe(
        '{"iss":"a","sub":"b","aud":"c","exp":1800000060,"iat":1800000000,"jti":"AAAAAAAAAAAAAAAAAAAAAA"}',
    );
});

test('what a token carries is one to 128 bytes, the subject asked first', async () => {
    const refusal = async (mint: Partial<Mint>) =>
        minted(mint).then(
            () => 'made',
            (error: unknown) => (error instanceof TokenError ? error.kind : String(error)),
        );
    for (const name of ['subject', 'issuer', 'audience'] as const) {
        expect(await refusal({ [name]: 'é'.repeat(64) })).toBe('made');
        for (const text of ['', `${'é'.repeat(64)}a`, 'a\ud800']) {
            expect(await refusal({ [name]: text }), name).toBe(`bad_${name}`);
        }
    }
    expect(await refusal({ subject: '', issuer: '', audience: '' })).toBe('bad_subject');
    expect(await refusal({ issuer: '', audience: '' })).toBe('bad_issuer');
});

describe('a token that is read', () => {
    test('is checked as its key is, whatever it asks', async () => {
        expect(await kind(await made(HEADER, CLAIMS))).toBe('read');
        for (const header of [
            { ...HEADER, alg: 'none' },
            { ...HEADER, alg: 'HS384' },
            { ...HEADER, alg: 'EdDSA' },
            { ...HEADER, alg: undefined },
            { ...HEADER, crit: ['b64'] },
            { ...HEADER, kid: 'e1' },
        ]) {
            const token = await made(header, CLAIMS);
            expect(await kind(token), JSON.stringify(header)).toBe('wrong_algorithm');
            const unsigned = token.slice(0, token.lastIndexOf('.') + 1);
            expect(await kind(unsigned)).toBe('wrong_algorithm');
        }
    });

    test('names a key that is held, and brings none', async () => {
        const jwk = { kty: 'oct', k: 'AA' };
        expect(await kind(await made({ ...HEADER, kid: 'k9', jwk }, CLAIMS))).toBe('unknown_key');
        expect(await kind(await made({ ...HEADER, kid: undefined }, CLAIMS))).toBe('unknown_key');
        expect(await kind(await made({ ...HEADER, jwk }, CLAIMS))).toBe('read');
        expect(await kind(await made({ ...HEADER, kid: 1 }, CLAIMS))).toBe('malformed');
    });

    test('is of the type of its purpose, which is asked before its claims', async () => {
        for (const typ of ['JWT', 'invite', 'Invite+jwt', 'application/invite+jwt', 7, undefined]) {
            expect(await kind(await made({ ...HEADER, typ }, '[]')), String(typ)).toBe(
                'wrong_purpose',
            );
        }
    });

    test('is believed for nothing before its signature holds', async () => {
        const [head, , tag] = (await made(HEADER, CLAIMS)).split('.') as [string, string, string];
        const [, other] = (await made(HEADER, '[]')).split('.') as [string, string];
        expect(await kind(`${head}.${other}.${tag}`)).toBe('bad_signature');
        expect(await kind(`${head}.${other}.`)).toBe('bad_signature');
    });

    test('is a JWS within its bound that claims what a token does', async () => {
        for (const text of ['', 'a.b', 'e30.e30.e30.e30']) {
            expect(await kind(text), text).toBe('malformed');
        }
        for (const claims of ['', '{', '[]', '7', '{}']) {
            expect(await kind(await made(HEADER, claims)), claims).toBe('malformed');
        }
        let most = '';
        for (let more = 2900; most.length !== MOST_TOKEN_BYTES && more < 3000; more++) {
            most = await made(HEADER, { ...CLAIMS, x: 'x'.repeat(more) });
        }
        expect(await kind(most)).toBe('read');
        expect(await kind(`${most}A`)).toBe('malformed');
    });

    test('says its times as whole seconds within their bounds', async () => {
        for (const name of ['iat', 'exp', 'jti']) {
            expect(await claiming({ [name]: undefined }), name).toBe('malformed');
        }
        for (const name of ['iat', 'exp', 'nbf']) {
            for (const time of [NOW + 0.5, -1, `${NOW}`, null, true, 1e300]) {
                expect(await claiming({ [name]: time }), `${name} ${String(time)}`).toBe(
                    'malformed',
                );
            }
        }
        expect(await kind(await made(HEADER, '{"exp":1.8000864e9,"iat":1.8e9,"jti":"a"}'))).toBe(
            'read',
        );
        const at = async (iat: number, exp: number) =>
            kind(await made(HEADER, { ...CLAIMS, iat, exp }), {}, iat);
        expect(await at(0, 1)).toBe('read');
        expect(await at(-1, 1)).toBe('malformed');
        expect(await at(MOST_SECOND - 1, MOST_SECOND)).toBe('read');
        expect(await at(MOST_SECOND, MOST_SECOND + 1)).toBe('malformed');
        expect(await at(NOW, NOW)).toBe('malformed');
        expect(await at(NOW, NOW + 1)).toBe('read');
        expect(await at(NOW, NOW + 34_560_000)).toBe('read');
        expect(await at(NOW, NOW + 34_560_001)).toBe('malformed');
    });

    test('is not valid before its nbf, nor before it was issued whatever that says', async () => {
        const later = await made(HEADER, { ...CLAIMS, nbf: NOW + 3600 });
        expect(await kind(later, {}, NOW + 3539)).toBe('not_yet_valid');
        expect(await kind(later, {}, NOW + 3540)).toBe('read');
        const early = await made(HEADER, { ...CLAIMS, nbf: 0 });
        expect(await kind(early, {}, NOW - 61)).toBe('not_yet_valid');
        expect(await kind(early, {}, NOW - 60)).toBe('read');
    });

    test('claims texts of one to 128 bytes, and passes over what is not known', async () => {
        const audience = 'é'.repeat(64);
        expect(await claiming({ sub: audience, iss: audience, jti: audience, x: null })).toBe(
            'read',
        );
        expect(await claiming({ aud: audience }, { audience })).toBe('read');
        for (const name of ['sub', 'iss', 'jti', 'aud']) {
            for (const text of ['', `${audience}a`, 7, null, {}]) {
                expect(await claiming({ [name]: text }), `${name} ${JSON.stringify(text)}`).toBe(
                    'malformed',
                );
            }
        }
        for (const name of ['sub', 'iss', 'jti']) {
            expect(await claiming({ [name]: ['a'] }), name).toBe('malformed');
        }
        expect(await claiming({ aud: ['a', 7] }, { audience: 'a' })).toBe('malformed');
    });

    test('is from the issuer that is expected, where one is', async () => {
        expect(await claiming({ iss: 'id' }, { issuer: 'id' })).toBe('read');
        expect(await claiming({ iss: 'id' }, { issuer: 'Id' })).toBe('wrong_issuer');
        expect(await claiming({}, { issuer: 'id' })).toBe('wrong_issuer');
        const claims = await keys.read(clock(), await minted({ issuer: 'id', subject: 's' }), {
            purpose: 'invite',
        });
        expect([claims.issuer, claims.subject]).toEqual(['id', 's']);
    });

    test('is for the reader, who says who they are where it says whom it is for', async () => {
        const audience = 'notes';
        expect(await claiming({ aud: 'notes' }, { audience })).toBe('read');
        expect(await claiming({ aud: ['mail', 'notes'] }, { audience })).toBe('read');
        for (const aud of ['mail', ['mail'], [], undefined]) {
            expect(await claiming({ aud }, { audience }), String(aud)).toBe('wrong_audience');
        }
        for (const aud of ['notes', ['notes'], []]) {
            expect(await claiming({ aud }), String(aud)).toBe('wrong_audience');
        }
        const both = { aud: 'notes', iss: 'id' };
        expect(await claiming(both, { audience: 'mail', issuer: 'other' })).toBe('wrong_issuer');
    });

    test('is read for what a token could carry', async () => {
        for (const text of ['', 'a'.repeat(129)]) {
            expect(await kind('', { issuer: text, audience: text })).toBe('bad_issuer');
            expect(await kind('', { audience: text })).toBe('bad_audience');
        }
        for (const purpose of ['in vite', 'at', 'LogOut']) {
            expect(await kind('', { purpose, issuer: '' }), purpose).toBe('bad_purpose');
        }
        expect(await kind('', { purpose: 'attendance' })).toBe('malformed');
        const longest = 'a'.repeat(128);
        expect(await kind('', { issuer: longest, audience: longest })).toBe('malformed');
    });
});
