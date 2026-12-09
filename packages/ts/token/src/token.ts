// The token itself, which never prints.

import { base64url } from '@nightworksio/lunarlight-crypto';
import type { Random } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Secret, inspectedAsRedacted } from '@nightworksio/lunarlight-secret';

import { RANDOM_BYTES } from './bounds.ts';
import { TokenError } from './error.ts';
import { Hash } from './hash.ts';

/** The host's source of random bytes. */
const HOST: Random = (bytes) => {
    crypto.getRandomValues(bytes);
};

/**
 * `count` bytes from `random`, the host's own where none is given; refused as `unrandom` where it
 * had none to give: no token is made from a weaker source.
 */
export function drawn(random: Random | undefined, count: number): Uint8Array<ArrayBuffer> {
    const bytes = new Uint8Array(count);
    try {
        (random ?? HOST)(bytes);
    } catch (error) {
        throw new TokenError('unrandom', String(error));
    }
    return bytes;
}

/**
 * A token, which opens what it was made for to whoever holds it.
 *
 * It is a `Secret`: printing, inspecting and encoding it write the redaction and never the token.
 * It leaves only through `expose`, where the caller writes it into the link or the cookie it is sent
 * in. Whoever keeps it keeps its `Hash` instead.
 */
export class Token {
    readonly #secret: Secret;

    /** @internal */
    constructor(token: string) {
        this.#secret = new Secret(token);
    }

    /**
     * A token of `RANDOM_BYTES` drawn from `random`, the host's own where none is given, and nothing
     * else, in base64url: one that carries no claim, for a caller that keeps its `Hash` and finds
     * what it opens by that, such as an API token. Refused as `unrandom` where `random` had no
     * bytes to give.
     */
    static random(random?: Random): Token {
        const bytes = drawn(random, RANDOM_BYTES);
        const token = new Token(base64url(bytes));
        bytes.fill(0);
        return token;
    }

    /** The token, to write into the link or the cookie it is sent in. */
    expose(): string {
        return this.#secret.expose();
    }

    /** The hash its owner keeps in its place. */
    hash(): Hash {
        return Hash.of(this.#secret.expose());
    }

    /** The redaction. */
    redacted(): string {
        return this.#secret.redacted();
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

inspectedAsRedacted(Token);
