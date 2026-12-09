// JSON Web Keys (RFC 7517), one at a time.

import { type Bytes, textOf, utf8 } from '@nightworksio/lunarlight-bytes';
import { type Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import {
    type Algorithm,
    type Curve,
    type KeyKind,
    curveLength,
    fits,
    fromJws,
} from './algorithm.ts';
import { fromBase64url } from './base64url.ts';
import { KeyError, naming } from './error.ts';
import { ED25519_SEED_LENGTH, PrivateKey, SharedKey } from './private.ts';
import { ED25519_LENGTH, MOST_TEXT_BYTES, PublicKey } from './public.ts';

/** The most lists and objects that one may be within, as the Rust crate reads JSON. */
const DEEPEST = 127;

/** Half of a character, which the other half does not follow or precede. */
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

/** The members of a JWK, as JSON reads them. */
type Members = Readonly<Record<string, unknown>>;

/** The key a JWK holds, and its private half where it has one. */
type Held = readonly [SharedKey | PublicKey, PrivateKey | undefined];

/**
 * One JSON Web Key: the key, and what its writer says it is for.
 *
 * A JWK with private members holds a {@link PrivateKey} beside its public key, and one of type
 * `oct` holds a {@link SharedKey}. Either is a secret, shown as its redaction wherever it would be
 * shown, and the text a private or shared key is read from is the caller's to hold as a secret,
 * which {@link Jwk.readSecret} takes.
 */
export class Jwk {
    readonly #id: string | undefined;
    readonly #algorithm: string | undefined;
    readonly #usage: string | undefined;
    readonly #key: SharedKey | PublicKey;
    readonly #private: PrivateKey | undefined;

    private constructor(
        [id, algorithm, usage]: readonly (string | undefined)[],
        [key, half]: Held,
    ) {
        this.#id = id;
        this.#algorithm = algorithm;
        this.#usage = usage;
        this.#key = key;
        this.#private = half;
    }

    /**
     * The JWK `json` holds. It throws a {@link KeyError} where `json` is longer than
     * {@link MOST_TEXT_BYTES}, is not a JSON object, or is not a key of type `RSA`, `EC` on P-256
     * or P-384, `OKP` on Ed25519, or `oct`, with the members that type requires.
     */
    static read(json: string | Uint8Array): Jwk {
        return Jwk.#text(typeof json === 'string' ? utf8(json) : json, undefined);
    }

    /** The JWK the secret `json` holds, as a private or shared key is kept, named after the secret. */
    static readSecret(json: Secret): Jwk {
        return Jwk.#text(utf8(json.expose()), json.name);
    }

    static #text(json: Uint8Array, name: string | undefined): Jwk {
        return naming(name, () => {
            if (json.length > MOST_TEXT_BYTES) {
                throw new KeyError('too_large');
            }
            const members = parsed(json);
            const id = member(members, 'kid');
            const algorithm = member(members, 'alg');
            const usage = member(members, 'use');
            const type = member(members, 'kty') ?? refused('json');
            return new Jwk([id, algorithm, usage], held(type, members, name));
        });
    }

    /** The key's id, its `kid`, where it has one. */
    id(): string | undefined {
        return this.#id;
    }

    /** The algorithm the key is for, its `alg`, where its writer names one. */
    algorithm(): string | undefined {
        return this.#algorithm;
    }

    /** What the key is for, its `use`: `sig` or `enc`, where its writer says. */
    usage(): string | undefined {
        return this.#usage;
    }

    /** The kind of the key. */
    kind(): KeyKind {
        return this.#key instanceof PublicKey ? this.#key.kind() : 'shared';
    }

    /** The public key, of a key that has one: the key a JWK of public members is, and the public half of a private one. */
    public(): PublicKey | undefined {
        return this.#key instanceof PublicKey ? this.#key : undefined;
    }

    /** The private key, of a JWK with private members. */
    private(): PrivateKey | undefined {
        return this.#private;
    }

    /** The shared key, of a JWK of type `oct`. */
    shared(): SharedKey | undefined {
        return this.#key instanceof SharedKey ? this.#key : undefined;
    }

    /** The key a signature is made with: the shared or the private key. */
    signing(): SharedKey | PrivateKey | undefined {
        return this.#private ?? this.shared();
    }

    /** The key a signature is checked with: the shared or the public key. */
    verifying(): SharedKey | PublicKey {
        return this.#key;
    }

    /**
     * Whether the key may sign or verify under `algorithm`: it is of the kind the algorithm takes,
     * its `alg` names that algorithm or nothing, and its `use` is `sig` or nothing. Taking the
     * algorithm from the token or the request alone would let its sender choose how it is checked,
     * so a verifier asks this of the key it found.
     */
    fits(algorithm: Algorithm): boolean {
        return (
            fits(algorithm, this.kind()) &&
            (this.#algorithm === undefined || fromJws(this.#algorithm) === algorithm) &&
            (this.#usage === undefined || this.#usage === 'sig')
        );
    }

    /** What a JWK shows of itself: its kind and its id, and never a key. */
    toString(): string {
        return `Jwk { kind: ${this.kind()}, id: ${this.#id ?? '-'} }`;
    }
}

/** The key of type `type` the members `members` hold. */
function held(type: string, members: Members, name: string | undefined): Held {
    switch (type) {
        case 'RSA':
            return rsa(members, name);
        case 'EC':
            return ec(members, name);
        case 'OKP':
            return okp(members, name);
        case 'oct':
            return [SharedKey.of(new SecretBytes(required(members, 'k'), name)), undefined];
        default:
            return refused('unsupported');
    }
}

/**
 * The key of type `RSA` `members` hold: public where it has no `d`, and private where it has `d`
 * and the five numbers that come with it.
 */
function rsa(members: Members, name: string | undefined): Held {
    const modulus = required(members, 'n');
    const exponent = required(members, 'e');
    const public_ = PublicKey.rsa(modulus, exponent);
    const secret = bytes(members, 'd');
    if (secret === undefined) {
        return [public_, undefined];
    }
    // A key of more than two primes is refused before its members are read.
    if (Object.hasOwn(members, 'oth')) {
        refused('unsupported');
    }
    const numbers = ['p', 'q', 'dp', 'dq', 'qi'].map((one) => bytes(members, one));
    // RFC 7518 lets a key be written with `d` alone. It is read with the primes, as every library
    // signs with them, so one without is refused.
    const given = numbers.filter((number) => number !== undefined);
    if (given.length !== numbers.length) {
        refused('unsupported');
    }
    return [public_, PrivateKey.rsaNumbers([modulus, exponent, secret, ...given], name)];
}

/** The key of type `EC` `members` hold, on the curve its `crv` names. */
function ec(members: Members, name: string | undefined): Held {
    const named = member(members, 'crv') ?? refused('json');
    const curve: Curve = named === 'P-256' || named === 'P-384' ? named : refused('unsupported');
    const x = required(members, 'x');
    const y = required(members, 'y');
    const length = curveLength(curve);
    // RFC 7518 has each coordinate written at the full length of the curve, so a shorter one is a
    // mistake and not a smaller number.
    if (x.length !== length || y.length !== length) {
        refused('invalid');
    }
    const point = new Uint8Array(1 + 2 * length);
    point.set([0x04]);
    point.set(x, 1);
    point.set(y, 1 + length);
    const public_ = PublicKey.ec(curve, point);
    const secret = bytes(members, 'd');
    if (secret === undefined) {
        return [public_, undefined];
    }
    if (secret.length !== length) {
        refused('invalid');
    }
    return [public_, PrivateKey.ec(curve, secret, point, name)];
}

/**
 * The key of type `OKP` `members` hold, which is read on Ed25519 alone (RFC 8037): X25519 agrees
 * on a key and signs nothing.
 */
function okp(members: Members, name: string | undefined): Held {
    if ((member(members, 'crv') ?? refused('json')) !== 'Ed25519') {
        refused('unsupported');
    }
    const x = required(members, 'x');
    if (x.length !== ED25519_LENGTH) {
        refused('invalid');
    }
    const public_ = PublicKey.ed25519(x);
    const seed = bytes(members, 'd');
    if (seed === undefined) {
        return [public_, undefined];
    }
    if (seed.length !== ED25519_SEED_LENGTH) {
        refused('invalid');
    }
    return [public_, PrivateKey.ed25519(seed, name)];
}

function refused(kind: KeyError['kind']): never {
    throw new KeyError(kind);
}

/**
 * The object `json` holds, read as the Rust crate reads JSON: half a character, a number past the
 * largest there is, and a value deeper than {@link DEEPEST} are refused, where `JSON.parse` would
 * take them.
 */
function parsed(json: Uint8Array): Members {
    const text = textOf(json);
    let read: unknown;
    try {
        read =
            text === undefined || tooDeep(text)
                ? undefined
                : JSON.parse(text, (key, value: unknown) => {
                      if (
                          HALF.test(key) ||
                          (typeof value === 'string' && HALF.test(value)) ||
                          value === Infinity ||
                          value === -Infinity
                      ) {
                          throw new KeyError('json');
                      }
                      return value;
                  });
    } catch {
        read = undefined;
    }
    return typeof read === 'object' && read !== null && !Array.isArray(read)
        ? (read as Members)
        : refused('json');
}

/** Whether `text` has a list or an object deeper than {@link DEEPEST}, outside of its strings. */
function tooDeep(text: string): boolean {
    let depth = 0;
    let within = false;
    let escaped = false;
    for (const character of text) {
        if (within) {
            // An escaped character is passed over, so an escaped quote ends nothing.
            within = escaped || character !== '"';
            escaped = !escaped && character === '\\';
        } else if (character === '"') {
            within = true;
        } else if (character === '[' || character === '{') {
            depth++;
            if (depth > DEEPEST) {
                return true;
            }
        } else if (character === ']' || character === '}') {
            depth--;
        }
    }
    return false;
}

/** The text of the member `name`, where it is there. A member that is not text is refused. */
function member(members: Members, name: string): string | undefined {
    if (!Object.hasOwn(members, name)) {
        return undefined;
    }
    const value = members[name];
    return typeof value === 'string' ? value : refused('json');
}

/**
 * The bytes the base64url member `name` holds, where it is there. JWS writes base64url without
 * padding, and with nothing in the bits after the last byte, so any other spelling is refused.
 */
function bytes(members: Members, name: string): Bytes | undefined {
    const text = member(members, name);
    return text === undefined ? undefined : (fromBase64url(text) ?? refused('encoding'));
}

/** The bytes of the member `name`, which the key's type requires. */
function required(members: Members, name: string): Bytes {
    return bytes(members, name) ?? refused('json');
}
