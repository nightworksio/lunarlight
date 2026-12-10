// What the vectors cannot hold: that nothing prints a token or a key, and how a refusal explains
// itself.
import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Jwk, SharedKey } from '@nightworksio/lunarlight-crypto';
import { codes } from '@nightworksio/lunarlight-problem';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { Hash, KINDS, Keys, Signing, Token, TokenError, refused } from '../src/index.ts';

/** The Ed25519 key of RFC 8037's appendix A.1, which is no credential. */
const ED25519 =
    '{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}';

/** The second the tests mint at: 2027-01-15T08:00:00Z. */
const NOW = 1_800_000_000;

const key = (): SharedKey => SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'TOKEN_KEY'));
const clock = (second = NOW): StoppedClock => new StoppedClock(new Date(second * 1000));
const zeros = (into: Uint8Array): void => {
    into.fill(0);
};

async function invite(): Promise<Token> {
    const minted = await Signing.hmac('k1', key()).mint(
        clock(),
        { purpose: 'invite', lasts: 86_400 },
        zeros,
    );
    return minted.token;
}

async function kind(made: Promise<unknown> | (() => unknown)): Promise<string | undefined> {
    try {
        await (typeof made === 'function' ? made() : made);
    } catch (error) {
        return error instanceof TokenError ? error.kind : String(error);
    }
    return undefined;
}

describe('a token', () => {
    test('never prints', async () => {
        const token = await invite();
        const written = token.expose();
        expect(
            written.startsWith('llt1.k1.invite.1800000000.1800086400.AAAAAAAAAAAAAAAAAAAAAA..'),
        ).toBe(true);
        for (const shown of [
            String(token),
            JSON.stringify(token),
            inspect(token),
            inspect({ token }),
        ]) {
            expect(shown).not.toContain(written);
            expect(shown).toContain('[REDACTED]');
        }
        expect(token.hash().toString()).toBe(Hash.of(written).toString());
    });

    test('is drawn from the host where no source is given', () => {
        const one = Token.random().expose();
        expect(one).toMatch(/^[A-Za-z0-9_-]{43}$/);
        expect(Token.random().expose()).not.toBe(one);
    });
});

describe('a key', () => {
    test('never prints, and says its id and its algorithm', () => {
        const public_ = Jwk.read(ED25519).public();
        if (public_ === undefined) {
            throw new TypeError('the key has a public half');
        }
        const signing = Signing.hmac('k1', key());
        const keys = Keys.none().hmac('k1', key()).ed25519('e1', public_);
        expect(signing.id()).toBe('k1');
        expect(JSON.stringify(signing)).toBe('{"id":"k1","algorithm":"HmacSha256"}');
        expect(JSON.stringify(keys)).toBe('{"k1":"HmacSha256","e1":"Ed25519"}');
        expect(keys.ids()).toEqual(['k1', 'e1']);
        expect(keys.size).toBe(2);
        expect(Keys.none().size).toBe(0);
        for (const shown of [inspect(signing), inspect(keys)]) {
            expect(shown).not.toContain('7, 7');
        }
        expect(inspect(keys)).toBe("Keys { k1: 'HmacSha256', e1: 'Ed25519' }");
        expect(inspect(Hash.of('t'), { breakLength: Infinity })).toBe(
            `Hash { hash: '${Hash.of('t').toString()}' }`,
        );
    });

    test('signs with Ed25519 what its public half reads', async () => {
        const jwk = Jwk.read(ED25519);
        const [private_, public_] = [jwk.private(), jwk.public()];
        if (private_ === undefined || public_ === undefined) {
            throw new TypeError('the key has both halves');
        }
        const signing = Signing.ed25519('e1', private_);
        const minted = await signing.mint(clock(), { purpose: 'invite', lasts: 60 }, zeros);
        const claims = await Keys.none()
            .ed25519('e1', public_)
            .read(clock(), minted.token.expose(), { purpose: 'invite' });
        expect(signing.algorithm()).toBe('Ed25519');
        expect(claims.hash().equals(minted.hash)).toBe(true);
    });
});

test('a leeway is whole seconds from none to 400 days', async () => {
    const token = (await invite()).expose();
    const keys = Keys.none().hmac('k1', key());
    const late = clock(NOW + 86_400);
    expect(await kind(keys.read(late, token, { purpose: 'invite', leeway: -60 }))).toBe('expired');
    expect(await kind(keys.read(late, token, { purpose: 'invite', leeway: Number.NaN }))).toBe(
        'expired',
    );
    const claims = await keys.read(late, token, {
        purpose: 'invite',
        leeway: Number.POSITIVE_INFINITY,
    });
    expect(claims.spend.until.getTime() / 1000).toBe(NOW + 86_400 + 34_560_000);
    expect((await keys.read(late, token, { purpose: 'invite', leeway: 0.9 + 59 })).keyId).toBe(
        'k1',
    );
});

test('a token lasts whole seconds and names a whole subject, and a clock that reads no time mints nothing', async () => {
    const signing = Signing.hmac('k1', key());
    const fraction = await signing.mint(clock(), { purpose: 'invite', lasts: 1.999 }, zeros);
    expect(fraction.expires.getTime() - fraction.issued.getTime()).toBe(1000);
    for (const lasts of [0.999, -1, Number.NaN, Number.POSITIVE_INFINITY, 400 * 86_400 + 1]) {
        expect(
            await kind(signing.mint(clock(), { purpose: 'invite', lasts }, zeros)),
            String(lasts),
        ).toBe('bad_lasts');
    }
    expect(
        await kind(
            signing.mint(clock(), { purpose: 'invite', lasts: 60, subject: 'a\ud800' }, zeros),
        ),
    ).toBe('bad_subject');
    const whole = await signing.mint(
        clock(),
        { purpose: 'invite', lasts: 60, subject: '\u{1f600}' },
        zeros,
    );
    expect(
        (
            await Keys.none()
                .hmac('k1', key())
                .read(clock(), whole.token.expose(), { purpose: 'invite' })
        ).subject,
    ).toBe('\u{1f600}');
    expect(
        await kind(
            signing.mint(
                new StoppedClock(new Date(Number.NaN)),
                { purpose: 'invite', lasts: 1 },
                zeros,
            ),
        ),
    ).toBe('bad_time');
});

test('a kept hash is found among others', async () => {
    const token = (await invite()).expose();
    const kept = Hash.of(token);
    const other = Hash.of('another');
    expect(Hash.among([other, kept, Hash.of(token)], token)).toBe(kept);
    expect(Hash.among([other], token)).toBeUndefined();
    expect(kept.hex()).toBe(kept.toString().slice('sha256:'.length));
    expect(JSON.stringify({ kept })).toBe(`{"kept":"${kept.toString()}"}`);
    expect(kept.holds('another')).toBe(false);
});

test('a token used once is refused the second time', async () => {
    const token = (await invite()).expose();
    const claims = await Keys.none().hmac('k1', key()).read(clock(), token, { purpose: 'invite' });
    expect(claims.once(true)).toBe(claims);
    expect(await kind(() => claims.once(false))).toBe('already_used');
});

test('each kind explains itself, and a forged token is not told apart by its part', () => {
    const { TOKEN: code } = codes('https://acme.example/errors', {
        TOKEN: { code: 'ACME-4', status: 403, title: 'Token', docs: 'Ask for a new link.' },
    });
    const what = (made: TokenError): string => made.explain(code).toJSON().detail;
    for (const each of KINDS) {
        const problem = new TokenError(each).explain(code);
        expect(problem.detail).toBe(new TokenError(each).message);
        expect(problem.means.startsWith('Whoever presented it')).toBe(refused(each));
    }
    expect(what(new TokenError('malformed'))).toBe(what(new TokenError('bad_signature')));
    expect(what(new TokenError('unknown_key'))).toBe(what(new TokenError('unknown_version')));
    expect(what(new TokenError('expired'))).not.toBe(what(new TokenError('already_used')));
    expect(new TokenError('unrandom', 'none left').message).toBe(
        'no random bytes could be drawn: none left',
    );
    expect(new TokenError('unrandom').name).toBe('TokenError');
});
