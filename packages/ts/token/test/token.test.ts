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
        expect(written.startsWith('eyJ')).toBe(true);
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

    test('wipes the bytes it was drawn in once it is written', () => {
        let given = new Uint8Array();
        const token = Token.random((into) => {
            into.fill(9);
            given = into;
        });
        expect(token.expose()).toBe('CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk');
        expect([...given]).toEqual(new Array<number>(32).fill(0));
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

test('a clock that reads no time reads a token as expired', async () => {
    const token = (await invite()).expose();
    const stopped = { now: () => new Date(Number.NaN) };
    const read = Keys.none().hmac('k1', key()).read(stopped, token, { purpose: 'invite' });
    expect(await kind(read)).toBe('expired');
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
                { now: () => new Date(Number.NaN) },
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
    // A kept hash is the whole text, nothing before it.
    expect(Hash.read(kept.toString()).equals(kept)).toBe(true);
    expect(await kind(() => Hash.read(`x${kept.toString()}`))).toBe('bad_hash');
    expect(kept.hex()).toBe(kept.toString().slice('sha256:'.length));
    expect(Hash.readHex(kept.hex()).equals(kept)).toBe(true);
    expect(await kind(() => Hash.readHex(kept.toString()))).toBe('bad_hash');
    expect(await kind(() => Hash.readHex(`${kept.hex()}0`))).toBe('bad_hash');
    expect(JSON.stringify({ kept })).toBe(`{"kept":"${kept.toString()}"}`);
    expect(kept.holds('another')).toBe(false);
});

test('a token used once is refused the second time', async () => {
    const token = (await invite()).expose();
    const claims = await Keys.none().hmac('k1', key()).read(clock(), token, { purpose: 'invite' });
    expect(claims.once(true)).toBe(claims);
    expect(await kind(() => claims.once(false))).toBe('already_used');
});

test('each kind explains itself, and no refused token is told apart from another', () => {
    const { TOKEN: code } = codes('https://acme.example/errors', {
        TOKEN: { code: 'ACME-4', status: 403, title: 'Token', docs: 'Ask for a new link.' },
    });
    const what = (made: TokenError): string => made.explain(code).toJSON().detail;
    for (const each of KINDS) {
        const problem = new TokenError(each).explain(code);
        expect(problem.detail).toBe(new TokenError(each).message);
        expect(problem.means.startsWith('Whoever presented it')).toBe(refused(each));
    }
    expect(new Set(KINDS.filter(refused).map((each) => what(new TokenError(each)))).size).toBe(1);
    expect(new TokenError('unrandom', 'none left').message).toBe(
        'no random bytes could be drawn: none left',
    );
    expect(new TokenError('unrandom').name).toBe('TokenError');
    expect(new TokenError('malformed').message).toBe('the token is not written as a token is');
});

test('each kind explains what happened, what it means and what to do, as the crate does', () => {
    const { TOKEN: code } = codes('https://acme.example/errors', {
        TOKEN: { code: 'ACME-4', status: 403, title: 'Token', docs: 'Ask for a new link.' },
    });
    const refusedHere = 'Whoever presented it is not let in, and nothing it opens was done.';
    const unmade = 'No token was made or read.';
    const notAccepted = [
        'The token is not accepted.',
        refusedHere,
        'Ask for a new link or token, and use it once, as it was sent and before it expires.',
    ];
    const keyed = [
        'A key is not one tokens are signed or read with.',
        unmade,
        'Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes or more, or an Ed25519 key.',
    ];
    const carried = [
        'What a token was asked to carry is outside what a token carries.',
        unmade,
        'Name the purpose by 1 to 64 letters, digits, `-` and `_`, and not as a standard type of JWT such as `at`, let it last from a second to 400 days, and keep a subject, an issuer and an audience from 1 to 128 bytes.',
    ];
    const coded = [
        'A one-time code is not written as one.',
        unmade,
        'Give codes 6 to 10 digits, and TOTP codes 6 to 8, and keep a code as `hmac-sha256:` and the 64 lowercase hex digits its keeping wrote.',
    ];
    const explained: Readonly<Record<string, readonly string[]>> = {
        malformed: notAccepted,
        unknown_key: notAccepted,
        wrong_algorithm: notAccepted,
        bad_signature: notAccepted,
        wrong_purpose: notAccepted,
        wrong_issuer: notAccepted,
        wrong_audience: notAccepted,
        not_yet_valid: notAccepted,
        expired: notAccepted,
        already_used: notAccepted,
        bad_key_id: keyed,
        weak_key: keyed,
        wrong_key: keyed,
        bad_purpose: carried,
        bad_lasts: carried,
        bad_subject: carried,
        bad_issuer: carried,
        bad_audience: carried,
        bad_time: [
            'The clock reads a time no token is written at.',
            unmade,
            "Check the host's clock.",
        ],
        bad_hash: [
            'A kept hash of a token is not written as one.',
            unmade,
            "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256.",
        ],
        bad_digits: coded,
        bad_code: coded,
        bad_kept: coded,
        bad_secret: [
            'A TOTP secret is not written as one.',
            unmade,
            'Give the secret as the base32 an authenticator app shows, of 16 to 64 bytes; draw a new one as 20 random bytes.',
        ],
        bad_step: [
            'A TOTP step is not one a code is worked out at.',
            unmade,
            'Give a step as a whole number from 0 to 2^53 - 1: the step a check answered, kept as it was answered.',
        ],
        bad_label: [
            'An authenticator app cannot list a code under the name it was given.',
            unmade,
            'Name the application and the account by 1 to 128 bytes each, with no `:` in either.',
        ],
        crypto: [
            'The key could not sign or check a token here.',
            unmade,
            'Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take.',
        ],
        unrandom: [
            'No random bytes could be drawn.',
            unmade,
            'Check that the host has a source of random bytes; no token is made from a weaker one.',
        ],
    };
    expect(Object.keys(explained)).toEqual(KINDS);
    for (const each of KINDS) {
        const { what, means, todo, said, detailSaid } = new TokenError(each).explain(code);
        expect([what, means, todo], each).toEqual(explained[each]);
        // Missing random bytes are said as every package says them; what to do is the token's own.
        const group = each === 'unrandom' ? 'token.explained.unrandom.what' : said?.what.id;
        expect(said?.todo.id, each).toBe(group?.replace(/what$/, 'todo'));
        expect(said?.means.id).toBe(
            refused(each) ? 'token.explained.refused.means' : 'token.explained.unmade',
        );
        expect(detailSaid?.id).toBe(
            each === 'unrandom'
                ? 'said.refused.unrandom'
                : `token.${refused(each) ? 'refused' : 'unmade'}.${each}`,
        );
    }
});

test('what a port said is private in what an error says, and a bound is a number in it', () => {
    for (const [kind, id] of [
        ['crypto', 'token.thrown.crypto'],
        ['unrandom', 'said.unrandom.thrown'],
    ] as const) {
        const failed = new TokenError(kind, 'Error: it is gone');
        expect(failed.message).toBe(`${new TokenError(kind).message}: Error: it is gone`);
        expect(JSON.stringify(failed.said)).toBe(`{"id":"${id}","arguments":{"reason":null}}`);
    }
    expect(JSON.stringify(new TokenError('bad_digits').said)).toBe(
        '{"id":"token.unmade.bad_digits","arguments":{"fewest":6,"most":10,"totp_fewest":6,"totp_most":8}}',
    );
});
