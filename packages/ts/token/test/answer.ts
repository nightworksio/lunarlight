// What this package answers for a vector of `vectors/token/`, here and inside workerd, as
// `vectors/token/README.md` describes them.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Jwk } from '@nightworksio/lunarlight-crypto';
import type { Random } from '@nightworksio/lunarlight-crypto-rustcrypto';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { Hash, Keys, Signing, Token } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export async function answer(input: Fields): Promise<unknown> {
    const { kind, ...rest } = input;
    switch (kind) {
        case 'mint':
            return mint(rest);
        case 'read':
        case 'once':
            return read(rest);
        case 'hash':
            return hash(rest);
        case 'random':
            return random(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

async function mint(input: Fields): Promise<unknown> {
    const { signing, purpose, lasts, subject, now, nonce } = fields(input, [
        'signing',
        'purpose',
        'lasts',
        'subject',
        'now',
        'nonce',
    ]);
    const { id, jwk } = fields(signing, ['id', 'jwk']);
    const key = Jwk.read(JSON.stringify(jwk));
    const shared = key.shared();
    const private_ = key.private();
    const signer =
        shared !== undefined
            ? Signing.hmac(text(id), shared)
            : Signing.ed25519(text(id), private_ ?? refuse(`${text(id)} is no key that signs`));
    const minted = await signer.mint(
        clock(now),
        { purpose: text(purpose), lasts: whole(lasts), subject: optional(subject) },
        drawing(text(nonce)),
    );
    return {
        token: minted.token.expose(),
        hash: minted.hash.toString(),
        issued: written(minted.issued),
        expires: written(minted.expires),
    };
}

async function read(input: Fields): Promise<unknown> {
    const {
        keys: entries,
        token,
        purpose,
        now,
        leeway,
        written: spent,
    } = fields(input, ['keys', 'token', 'purpose', 'now', 'leeway', 'written']);
    let keys = Keys.none();
    for (const entry of list(entries)) {
        const { id, jwk } = fields(entry, ['id', 'jwk']);
        const key = Jwk.read(JSON.stringify(jwk));
        const shared = key.shared();
        keys =
            shared !== undefined
                ? keys.hmac(text(id), shared)
                : keys.ed25519(
                      text(id),
                      key.public() ?? refuse(`${text(id)} is no key that reads`),
                  );
    }
    let claims = await keys.read(clock(now), text(token), {
        purpose: text(purpose),
        leeway: leeway === undefined ? undefined : whole(leeway),
    });
    if (spent !== undefined) {
        claims = claims.once(spent === true);
    }
    return {
        key_id: claims.keyId,
        purpose: claims.purpose,
        issued: written(claims.issued),
        expires: written(claims.expires),
        subject: claims.subject ?? null,
        hash: claims.hash().toString(),
        until: written(claims.spend.until),
    };
}

function hash(input: Fields): unknown {
    const { token, written: kept } = fields(input, ['token', 'written']);
    if (kept === undefined) {
        const hashed = Hash.of(text(token));
        if (!Hash.read(hashed.toString()).equals(hashed)) {
            throw new TypeError('a hash does not read back as itself');
        }
        return hashed.toString();
    }
    return Hash.read(text(kept)).holds(text(token));
}

function random(input: Fields): unknown {
    const { drawn } = fields(input, ['drawn']);
    const token = Token.random(drawing(text(drawn)));
    return { token: token.expose(), hash: token.hash().toString() };
}

/** A source of random bytes that gives the bytes `hexDigits` writes, and none once they run out. */
function drawing(hexDigits: string): Random {
    const bytes = Uint8Array.from(hexDigits.match(/../g) ?? [], (pair) =>
        Number.parseInt(pair, 16),
    );
    let at = 0;
    return (into) => {
        if (at + into.length > bytes.length) {
            throw new RangeError('no more bytes');
        }
        into.set(bytes.subarray(at, at + into.length));
        at += into.length;
    };
}

function clock(now: unknown): StoppedClock {
    return new StoppedClock(new Date(text(now)));
}

function whole(value: unknown): number {
    if (!Number.isSafeInteger(value)) {
        throw new TypeError(`${JSON.stringify(value)} is no whole number`);
    }
    return value as number;
}

/** An instant as a vector writes it: to the second, in UTC. */
function written(at: Date): string {
    return at.toISOString().replace(/\.\d{3}Z$/, 'Z');
}

function refuse(why: string): never {
    throw new TypeError(why);
}
