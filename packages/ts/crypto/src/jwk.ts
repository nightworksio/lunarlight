// JSON Web Keys (RFC 7517), one at a time and as a set.

import { type Bytes, byUnits, counts, jsonUnique, utf8 } from '@nightworksio/lunarlight-shared';
import { type Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

import {
    type Algorithm,
    type Curve,
    type KeyKind,
    curveLength,
    fits,
    fromJws,
    jwsNameOf,
} from './algorithm.ts';
import { KeyError, naming } from './error.ts';
import { PrivateKey, SharedKey } from './private.ts';
import { MOST_TEXT_BYTES, PublicKey } from './public.ts';

/** The members of a JWK, as JSON reads them. */
type Members = Readonly<Record<string, unknown>>;

/** The key a JWK holds, and its private half where it has one. */
type Held = readonly [SharedKey | PublicKey, PrivateKey | undefined];

/** The most bytes of JSON a set is read from by default: 256 KiB, as in Rust. */
const BYTES = 256 * 1024;

/** The most keys a set holds by default: 64, as in Rust. */
const KEYS = 64;

/**
 * How much of a JWK set is read: how many bytes of JSON, and how many keys, those passed over
 * among them. 256 KiB and 64 keys, as in Rust: room for every key a provider publishes at once,
 * several times over.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #keys: number;

    /**
     * At most `bytes` bytes of JSON, at most `keys` keys.
     *
     * @throws {RangeError} where either is not a whole number, or is negative
     */
    constructor(bytes: number = BYTES, keys: number = KEYS) {
        [this.#bytes, this.#keys] = counts(bytes, keys);
    }

    /**
     * The same limits, reading at most `bytes` bytes of JSON.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#keys);
    }

    /**
     * The same limits, reading a set of at most `keys` keys, those passed over among them.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    keys(keys: number): Limits {
        return new Limits(this.#bytes, keys);
    }

    /** The most bytes of JSON. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most keys in the set, those passed over among them. */
    mostKeys(): number {
        return this.#keys;
    }
}

/** The JWK the members `members` are, named `name`; made inside {@link Jwk}, which alone constructs one. */
let fromMembers: (members: Members, name: string | undefined) => Jwk;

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
        [key, half]: Held,
        [id, algorithm, usage]: readonly (string | undefined)[] = [],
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
            return fromMembers(jsonUnique(json) ?? refused('json'), name);
        });
    }

    static {
        fromMembers = (members, name) => {
            const id = member(members, 'kid');
            const algorithm = member(members, 'alg');
            const usage = member(members, 'use');
            const type = member(members, 'kty') ?? refused('json');
            return new Jwk(held(type, members, name), [id, algorithm, usage]);
        };
    }

    /**
     * The JWK of the public key `key`, with no `kid`, `alg` or `use`, for a set that is published;
     * nothing for an ML-DSA key, which JWS gives no form.
     */
    static publicOf(key: PublicKey): Jwk | undefined {
        return key.toJwk() === undefined ? undefined : new Jwk([key, undefined]);
    }

    /** The same key, named `id` by its `kid`. */
    withId(id: string): Jwk {
        return new Jwk([this.#key, this.#private], [id, this.#algorithm, this.#usage]);
    }

    /**
     * The same key, for `algorithm` alone by its `alg`: its JWS name, and none where JWS gives it
     * none, since a JWK names an algorithm by that name alone.
     */
    withAlgorithm(algorithm: Algorithm): Jwk {
        return new Jwk([this.#key, this.#private], [this.#id, jwsNameOf(algorithm), this.#usage]);
    }

    /**
     * The same key, for `usage` alone by its `use`: `sig` for a key that signs, `enc` for one that
     * encrypts.
     */
    withUsage(usage: string): Jwk {
        return new Jwk([this.#key, this.#private], [this.#id, this.#algorithm, usage]);
    }

    /**
     * The key as a set publishes it: the public members its type requires, and its `kid`, `alg`
     * and `use` where it has them, in the order of their names and with no white space, as the
     * Rust crate writes it; nothing for a shared key or an ML-DSA key, neither of which is
     * published. A private key is written as its public half alone.
     */
    toPublicJson(): string | undefined {
        const written = this.public()?.toJwk();
        if (written === undefined) {
            return undefined;
        }
        const members = new Map(Object.entries(JSON.parse(written) as Record<string, string>));
        for (const [name, value] of [
            ['alg', this.#algorithm],
            ['kid', this.#id],
            ['use', this.#usage],
        ] as const) {
            if (value !== undefined) {
                members.set(name, value);
            }
        }
        // The names are ASCII, so the order of their units of UTF-16 is that of their bytes.
        const names = [...members.keys()].sort(byUnits);
        return `{${names
            .map((name) => `${JSON.stringify(name)}:${JSON.stringify(members.get(name))}`)
            .join(',')}}`;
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

/**
 * The keys of a JWK set, as an issuer publishes them.
 *
 * A member of a type, a curve or a form that is not read here, or one without a member its type
 * needs or with a value out of range, is passed over, as RFC 7517 (section 5) asks, so one new key
 * in a set does not stop the others from being found. {@link JwkSet.skipped} counts them, and
 * {@link JwkSet.skips} says whether one of them named itself by an id: a token that names such a
 * key names one that cannot be used, and not one to fetch the set again for. The set is still
 * bounded by its {@link Limits}: what is passed over counts towards them.
 */
export class JwkSet {
    readonly #keys: readonly Jwk[];
    readonly #skipped: readonly (string | undefined)[];

    private constructor(keys: readonly Jwk[], skipped: readonly (string | undefined)[]) {
        this.#keys = keys;
        this.#skipped = skipped;
    }

    /**
     * The keys of the set `json` holds, within `limits`. It throws a {@link KeyError} of
     * `too_large` where `json` passes a limit, and of `json` where it is not a JSON object with a
     * list of `keys`, or names a member twice, in the set or in one of its keys: of the two one
     * reader keeps the first and another the last.
     */
    static read(json: string | Uint8Array, limits: Limits = new Limits()): JwkSet {
        const bytes = typeof json === 'string' ? utf8(json) : json;
        if (bytes.length > limits.mostBytes()) {
            refused('too_large');
        }
        const listed = (jsonUnique(bytes) ?? refused('json'))['keys'];
        if (!Array.isArray(listed)) {
            refused('json');
        }
        if (listed.length > limits.mostKeys()) {
            refused('too_large');
        }
        const keys: Jwk[] = [];
        const skipped: (string | undefined)[] = [];
        for (const member of listed as unknown[]) {
            // A member that is no object has no `kty` of its own, nor a `kid`.
            const one = (member ?? {}) as Members;
            try {
                keys.push(fromMembers(one, undefined));
            } catch {
                // A member is JSON, so what refuses it is a `KeyError`.
                const id = one['kid'];
                skipped.push(typeof id === 'string' ? id : undefined);
            }
        }
        return new JwkSet(keys, skipped);
    }

    /** A set of `keys`, in their order, to be published with {@link JwkSet.toJson}. */
    static of(keys: Iterable<Jwk>): JwkSet {
        return new JwkSet([...keys], []);
    }

    /** The same set with `key` after its keys. */
    with(key: Jwk): JwkSet {
        return new JwkSet([...this.#keys, key], this.#skipped);
    }

    /**
     * The set as an issuer publishes it, `{"keys":[…]}`: each key as {@link Jwk.toPublicJson}
     * writes it, in the order of the set, with no white space, and a shared key or an ML-DSA key
     * left out, as the Rust crate writes it.
     */
    toJson(): string {
        const keys = this.#keys.flatMap((key) => key.toPublicJson() ?? []);
        return `{"keys":[${keys.join(',')}]}`;
    }

    /** The first key whose `kid` is `id`. */
    find(id: string): Jwk | undefined {
        return this.#keys.find((key) => key.id() === id);
    }

    /** Every key that was read, in the order of the set. */
    keys(): readonly Jwk[] {
        return this.#keys;
    }

    /** The one key that was read, where the set holds exactly one. */
    only(): Jwk | undefined {
        return this.#keys.length === 1 ? this.#keys[0] : undefined;
    }

    /** How many keys of the set were passed over. */
    skipped(): number {
        return this.#skipped.length;
    }

    /** Whether a member the set passed over has the `kid` `id`. */
    skips(id: string): boolean {
        return this.#skipped.includes(id);
    }

    /** What a set shows of itself: how many keys it read and passed over, and never a key. */
    toString(): string {
        return `JwkSet { keys: ${this.#keys.length}, skipped: ${this.#skipped.length} }`;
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
    // A secret of another length than the curve's is refused as `invalid` where the key is made.
    const secret = bytes(members, 'd');
    return [public_, secret === undefined ? undefined : PrivateKey.ec(curve, secret, point, name)];
}

/**
 * The key of type `OKP` `members` hold, which is read on Ed25519 alone (RFC 8037): X25519 agrees
 * on a key and signs nothing.
 */
function okp(members: Members, name: string | undefined): Held {
    if ((member(members, 'crv') ?? refused('json')) !== 'Ed25519') {
        refused('unsupported');
    }
    // A key of another length is refused as `invalid` where it is made.
    const public_ = PublicKey.ed25519(required(members, 'x'));
    // A seed of another length is refused as `invalid` where the key is made.
    const seed = bytes(members, 'd');
    return [public_, seed === undefined ? undefined : PrivateKey.ed25519(seed, name)];
}

function refused(kind: KeyError['kind']): never {
    throw new KeyError(kind);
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
