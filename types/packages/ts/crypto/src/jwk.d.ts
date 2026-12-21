import { type Secret } from '../../secret/src/index.ts';
import { type Algorithm, type KeyKind } from './algorithm.ts';
import { PrivateKey, SharedKey } from './private.ts';
import { PublicKey } from './public.ts';
/**
 * How much of a JWK set is read: how many bytes of JSON, and how many keys, those passed over
 * among them. 256 KiB and 64 keys, as in Rust: room for every key a provider publishes at once,
 * several times over.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export declare class Limits {
    #private;
    /**
     * At most `bytes` bytes of JSON, at most `keys` keys.
     *
     * @throws {RangeError} where either is not a whole number, or is negative
     */
    constructor(bytes?: number, keys?: number);
    /**
     * The same limits, reading at most `bytes` bytes of JSON.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits;
    /**
     * The same limits, reading a set of at most `keys` keys, those passed over among them.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    keys(keys: number): Limits;
    /** The most bytes of JSON. */
    mostBytes(): number;
    /** The most keys in the set, those passed over among them. */
    mostKeys(): number;
}
/**
 * One JSON Web Key: the key, and what its writer says it is for.
 *
 * A JWK with private members holds a {@link PrivateKey} beside its public key, and one of type
 * `oct` holds a {@link SharedKey}. Either is a secret, shown as its redaction wherever it would be
 * shown, and the text a private or shared key is read from is the caller's to hold as a secret,
 * which {@link Jwk.readSecret} takes.
 */
export declare class Jwk {
    #private;
    private constructor();
    /**
     * The JWK `json` holds. It throws a {@link KeyError} where `json` is longer than
     * {@link MOST_TEXT_BYTES}, is not a JSON object, or is not a key of type `RSA`, `EC` on P-256
     * or P-384, `OKP` on Ed25519, or `oct`, with the members that type requires.
     */
    static read(json: string | Uint8Array): Jwk;
    /** The JWK the secret `json` holds, as a private or shared key is kept, named after the secret. */
    static readSecret(json: Secret): Jwk;
    /**
     * The JWK of the public key `key`, with no `kid`, `alg` or `use`, for a set that is published;
     * nothing for an ML-DSA key, which JWS gives no form.
     */
    static publicOf(key: PublicKey): Jwk | undefined;
    /** The same key, named `id` by its `kid`. */
    withId(id: string): Jwk;
    /**
     * The same key, for `algorithm` alone by its `alg`: its JWS name, and none where JWS gives it
     * none, since a JWK names an algorithm by that name alone.
     */
    withAlgorithm(algorithm: Algorithm): Jwk;
    /**
     * The same key, for `usage` alone by its `use`: `sig` for a key that signs, `enc` for one that
     * encrypts.
     */
    withUsage(usage: string): Jwk;
    /**
     * The key as a set publishes it: the public members its type requires, and its `kid`, `alg`
     * and `use` where it has them, in the order of their names and with no white space, as the
     * Rust crate writes it; nothing for a shared key or an ML-DSA key, neither of which is
     * published. A private key is written as its public half alone.
     */
    toPublicJson(): string | undefined;
    /** The key's id, its `kid`, where it has one. */
    id(): string | undefined;
    /** The algorithm the key is for, its `alg`, where its writer names one. */
    algorithm(): string | undefined;
    /** What the key is for, its `use`: `sig` or `enc`, where its writer says. */
    usage(): string | undefined;
    /** The kind of the key. */
    kind(): KeyKind;
    /** The public key, of a key that has one: the key a JWK of public members is, and the public half of a private one. */
    public(): PublicKey | undefined;
    /** The private key, of a JWK with private members. */
    private(): PrivateKey | undefined;
    /** The shared key, of a JWK of type `oct`. */
    shared(): SharedKey | undefined;
    /** The key a signature is made with: the shared or the private key. */
    signing(): SharedKey | PrivateKey | undefined;
    /** The key a signature is checked with: the shared or the public key. */
    verifying(): SharedKey | PublicKey;
    /**
     * Whether the key may sign or verify under `algorithm`: it is of the kind the algorithm takes,
     * its `alg` names that algorithm or nothing, and its `use` is `sig` or nothing. Taking the
     * algorithm from the token or the request alone would let its sender choose how it is checked,
     * so a verifier asks this of the key it found.
     */
    fits(algorithm: Algorithm): boolean;
    /** What a JWK shows of itself: its kind and its id, and never a key. */
    toString(): string;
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
export declare class JwkSet {
    #private;
    private constructor();
    /**
     * The keys of the set `json` holds, within `limits`. It throws a {@link KeyError} of
     * `too_large` where `json` passes a limit, and of `json` where it is not a JSON object with a
     * list of `keys`.
     */
    static read(json: string | Uint8Array, limits?: Limits): JwkSet;
    /** A set of `keys`, in their order, to be published with {@link JwkSet.toJson}. */
    static of(keys: Iterable<Jwk>): JwkSet;
    /** The same set with `key` after its keys. */
    with(key: Jwk): JwkSet;
    /**
     * The set as an issuer publishes it, `{"keys":[…]}`: each key as {@link Jwk.toPublicJson}
     * writes it, in the order of the set, with no white space, and a shared key or an ML-DSA key
     * left out, as the Rust crate writes it.
     */
    toJson(): string;
    /** The first key whose `kid` is `id`. */
    find(id: string): Jwk | undefined;
    /** Every key that was read, in the order of the set. */
    keys(): readonly Jwk[];
    /** The one key that was read, where the set holds exactly one. */
    only(): Jwk | undefined;
    /** How many keys of the set were passed over. */
    skipped(): number;
    /** Whether a member the set passed over has the `kid` `id`. */
    skips(id: string): boolean;
    /** What a set shows of itself: how many keys it read and passed over, and never a key. */
    toString(): string;
}
