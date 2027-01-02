// The one key new tokens are signed with, and the tokens it mints.

import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type Algorithm,
    JwtClaims,
    PrivateKey,
    SharedKey,
    jwtHeader,
    sign as signed,
} from '@nightworksio/lunarlight-crypto';
import { type Random, sign } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { secondInDate, utf8 } from '@nightworksio/lunarlight-shared';

import { FEWEST_KEY_BYTES, JTI_BYTES, MOST_LIFE, MOST_SECOND } from './bounds.ts';
import { TokenError, unsignable } from './error.ts';
import { at, carried, name, purposed, typ } from './format.ts';
import type { Hash } from './hash.ts';
import { Token, drawn } from './token.ts';
import { handed, minted } from './wasm.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/** What a token is minted for. */
export interface Mint {
    /** What the token is for, such as `invite`: a token for one purpose never opens another. */
    readonly purpose: string;
    /**
     * How many seconds it lasts from the second it is issued, from 1 to `MOST_LIFE`: its whole
     * seconds, as the Rust crate counts a `Duration`'s, so 1.5 lasts one second and 0.5 none.
     */
    readonly lasts: number;
    /**
     * What it is about, in the caller's own words, such as the id of the project an invite is to:
     * 1 to `MOST_SUBJECT_BYTES` bytes of UTF-8, written into the token where anyone who holds it
     * reads it, so an id and never a secret.
     */
    readonly subject?: string | undefined;
    /**
     * Who made it, its `iss`, for a token read by an application that takes them from more than one:
     * as long as a subject at most.
     */
    readonly issuer?: string | undefined;
    /**
     * Whom it is for alone, its `aud`, for an issuer whose tokens more than one application reads, so
     * that none of them can present to another what was presented to it. Whoever reads it has to name
     * itself, as `Expect.audience`. As long as a subject at most.
     */
    readonly audience?: string | undefined;
}

/** A token that was minted, with what its owner keeps of it. */
export interface Minted {
    /** The token, to write into the link it is sent in. */
    readonly token: Token;
    /** The hash its owner keeps in its place: the store never holds the token. */
    readonly hash: Hash;
    /** The second it was issued at. */
    readonly issued: Date;
    /** The second it expires at. */
    readonly expires: Date;
}

/** `id`, where it is a key id; refused as `bad_key_id` where it is not. */
export function keyId(id: string): string {
    if (!name(id)) {
        throw new TokenError('bad_key_id');
    }
    return id;
}

/** `key`, where it is long enough to sign a token with; refused as `weak_key` where it is not. */
export function strong(key: SharedKey): SharedKey {
    const bytes = key.exposeBytes();
    const long = bytes.length >= FEWEST_KEY_BYTES;
    bytes.fill(0);
    if (!long) {
        throw new TokenError('weak_key');
    }
    return key;
}

/**
 * The one key new tokens are signed with, by its id.
 *
 * HMAC-SHA-256 under a shared key is the default: the application that mints a token is the one
 * that reads it. Ed25519 is for one that mints tokens another reads, which holds only the public
 * half. The key, not the token, says which: a token that names another algorithm is refused.
 * A key is rotated by signing with a new one while `Keys` still reads under the old.
 */
export class Signing {
    readonly #id: string;
    readonly #key: SharedKey | PrivateKey;

    private constructor(id: string, key: SharedKey | PrivateKey) {
        this.#id = id;
        this.#key = key;
    }

    /**
     * The shared key `key`, by `id`, that signs with HMAC-SHA-256; refused as `bad_key_id` where
     * `id` is no key id, and as `weak_key` where `key` is shorter than `FEWEST_KEY_BYTES`.
     */
    static hmac(id: string, key: SharedKey): Signing {
        return new Signing(keyId(id), strong(key));
    }

    /**
     * The private key `key`, by `id`, that signs with Ed25519; refused as `bad_key_id` where `id` is
     * no key id, and as `wrong_key` where `key` is not an Ed25519 key.
     */
    static ed25519(id: string, key: PrivateKey): Signing {
        const checked = keyId(id);
        if (key.kind() !== 'ed25519') {
            throw new TokenError('wrong_key');
        }
        return new Signing(checked, key);
    }

    /** The id written into every token it signs. */
    id(): string {
        return this.#id;
    }

    /** The algorithm its key signs with. */
    algorithm(): Algorithm {
        return this.#key instanceof SharedKey ? 'HmacSha256' : 'Ed25519';
    }

    /**
     * A token as `mint` asks, signed with this key, issued at the second `clock` reads, with its
     * `jti` drawn from `random`, the host's own where none is given.
     *
     * It is refused, in the order they are asked, as `bad_purpose`, `bad_lasts`, `bad_subject`,
     * `bad_issuer` and `bad_audience` where `mint` is outside what a token carries, `bad_time` where
     * the clock reads before 1970 or so late that the token would expire past `MOST_SECOND`,
     * `unrandom` where `random` had no bytes to give, and `crypto` where the key could not sign.
     */
    async mint(clock: Clock, mint: Mint, random?: Random): Promise<Minted> {
        const asked = handed();
        if (asked !== undefined) {
            return minted(asked, this.#id, this.#key, clock, mint, random);
        }
        const { purpose, subject, issuer, audience } = mint;
        const lasts = Math.floor(mint.lasts);
        if (!purposed(purpose)) {
            throw new TokenError('bad_purpose');
        }
        if (!(lasts >= 1 && lasts <= MOST_LIFE)) {
            throw new TokenError('bad_lasts');
        }
        for (const [text, refusal] of [
            [subject, 'bad_subject'],
            [issuer, 'bad_issuer'],
            [audience, 'bad_audience'],
        ] as const) {
            if (text !== undefined && !carried(text)) {
                throw new TokenError(refusal);
            }
        }
        const issued = secondInDate(clock.now());
        // Asked before the sum, which then stays exact. A clock that reads no time is no second.
        if (!(issued >= 0 && issued <= MOST_SECOND - lasts)) {
            throw new TokenError('bad_time');
        }
        const expires = issued + lasts;
        const jti = drawn(random, JTI_BYTES);
        const algorithm = this.algorithm();
        const header = jwtHeader(algorithm, this.#id, typ(purpose));
        // In the order RFC 7519 names the claims.
        const claims = [
            ['iss', issuer] as const,
            ['sub', subject] as const,
            ['aud', audience] as const,
        ]
            .reduce(
                (made, [claim, text]) => (text === undefined ? made : made.text(claim, text)),
                new JwtClaims(),
            )
            .number('exp', expires)
            .number('iat', issued)
            .text('jti', base64url(jti))
            .written();
        try {
            const made = await signed(sign, algorithm, this.#key, utf8(header), utf8(claims));
            const token = new Token(made.expose());
            return { token, hash: token.hash(), issued: at(issued), expires: at(expires) };
        } catch (error) {
            throw unsignable(error);
        }
    }

    /** Its id and its algorithm, never its key. */
    toJSON(): { id: string; algorithm: Algorithm } {
        return { id: this.#id, algorithm: this.algorithm() };
    }
}
