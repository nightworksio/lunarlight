// What this package answers for a vector of `vectors/token/`, here and inside workerd, as
// `vectors/token/README.md` describes them.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Jwk } from '@nightworksio/lunarlight-crypto';

import { type Fields, drawing, fields, list, optional, text } from '../../tools/vectors.ts';
import { Codes, Hash, KeptCode, Keys, Signing, Token, Totp } from '../src/index.ts';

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
        case 'code/mint':
            return mintCode(rest);
        case 'code/holds':
            return holdsCode(rest);
        case 'totp/code':
            return totpCode(rest);
        case 'totp/check':
            return totpCheck(rest);
        case 'totp/uri':
            return totpUri(rest);
        case 'totp/base32':
            return totpBase32(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

async function mint(input: Fields): Promise<unknown> {
    const { signing, purpose, lasts, subject, issuer, audience, now, nonce } = fields(input, [
        'signing',
        'purpose',
        'lasts',
        'subject',
        'issuer',
        'audience',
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
        {
            purpose: text(purpose),
            lasts: whole(lasts),
            subject: optional(subject),
            issuer: optional(issuer),
            audience: optional(audience),
        },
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
        issuer,
        audience,
        now,
        leeway,
        written: spent,
    } = fields(input, [
        'keys',
        'token',
        'purpose',
        'issuer',
        'audience',
        'now',
        'leeway',
        'written',
    ]);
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
        issuer: optional(issuer),
        audience: optional(audience),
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
        issuer: claims.issuer ?? null,
        hash: claims.hash().toString(),
        until: written(claims.spend.until),
    };
}

function hash(input: Fields): unknown {
    const { token, written: kept, hex } = fields(input, ['token', 'written', 'hex']);
    if (hex !== undefined) {
        return Hash.readHex(text(hex)).holds(text(token));
    }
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

/** The codes `key` keeps, of `digits` digits where it names them. */
function codesOf(key: unknown, digits: unknown): Codes {
    const shared =
        Jwk.read(JSON.stringify(key)).shared() ?? refuse('a code is kept under a shared key');
    const codes = Codes.of(shared);
    return digits === undefined ? codes : codes.digits(whole(digits));
}

async function mintCode(input: Fields): Promise<unknown> {
    const { key, purpose, subject, digits, drawn } = fields(input, [
        'key',
        'purpose',
        'subject',
        'digits',
        'drawn',
    ]);
    const codes = codesOf(key, digits);
    const minted = await codes.mint(text(purpose), text(subject), drawing(text(drawn)));
    const again = await codes.kept(text(purpose), text(subject), minted.code.expose());
    if (!again.equals(minted.kept)) {
        throw new TypeError('a minted code is not kept as its keeping writes it');
    }
    return { code: minted.code.expose(), kept: minted.kept.toString() };
}

async function holdsCode(input: Fields): Promise<unknown> {
    const { key, purpose, subject, digits, kept, presented } = fields(input, [
        'key',
        'purpose',
        'subject',
        'digits',
        'kept',
        'presented',
    ]);
    const codes = codesOf(key, digits);
    const read = KeptCode.read(text(kept));
    return codes.holds(read, text(purpose), text(subject), text(presented));
}

/** The TOTP secret `secret` writes in base32, of `digits` digits where it names them. */
function totpOf(secret: unknown, digits: unknown): Totp {
    const totp = Totp.fromBase32(text(secret));
    return digits === undefined ? totp : totp.digits(whole(digits));
}

async function totpCode(input: Fields): Promise<unknown> {
    const { secret, digits, step } = fields(input, ['secret', 'digits', 'step']);
    // A step as the case writes it, whatever it is: the package refuses one that is no step.
    return (await totpOf(secret, digits).code(step as number)).expose();
}

async function totpCheck(input: Fields): Promise<unknown> {
    const { secret, digits, now, presented, after } = fields(input, [
        'secret',
        'digits',
        'now',
        'presented',
        'after',
    ]);
    const held = await totpOf(secret, digits).check(
        clock(now),
        text(presented),
        // As the case writes it, `null` and text among them: the package refuses what is no step.
        after as number | undefined,
    );
    return held ?? null;
}

async function totpUri(input: Fields): Promise<unknown> {
    const { secret, digits, issuer, account } = fields(input, [
        'secret',
        'digits',
        'issuer',
        'account',
    ]);
    const totp = totpOf(secret, digits);
    const uri = totp.uri(text(issuer), text(account)).expose();
    // The code of a step reaches the module, where one is handed: the secret in the address is the
    // one its codes are worked out from.
    const again = Totp.fromBase32(new URL(uri).searchParams.get('secret') ?? '');
    if ((await again.digits(totp.length()).code(1)).expose() !== (await totp.code(1)).expose()) {
        throw new TypeError('the secret in an address works out another code');
    }
    return uri;
}

async function totpBase32(input: Fields): Promise<unknown> {
    const { secret } = fields(input, ['secret']);
    const totp = totpOf(secret, undefined);
    const written = totp.base32().expose();
    const again = Totp.fromBase32(written);
    if (again.base32().expose() !== written) {
        throw new TypeError('a secret does not read back as it is written');
    }
    // The code of a step reaches the module, where one is handed, as the reading's own answer.
    if ((await again.code(1)).expose() !== (await totp.code(1)).expose()) {
        throw new TypeError('a secret read again works out another code');
    }
    return written;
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
