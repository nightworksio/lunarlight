/**
 * A token kept as the SHA-256 of itself, written `sha256:` and 64 lowercase hex digits.
 *
 * Whoever issues a token keeps this and never the token, so a copy of the store opens nothing: a
 * token has 128 bits or more of random in it, so its hash cannot be guessed back. Two are compared
 * in constant time, so a lookup by a presented token does not tell how much of a kept hash it
 * matched.
 */
export declare class Hash {
    #private;
    private constructor();
    /** The hash of `token`, as it is presented. */
    static of(token: string): Hash;
    /** The hash a store kept, as `toString` writes it; refused as `bad_hash` where it is not so. */
    static read(written: string): Hash;
    /**
     * The first of `hashes` that `token` is the hash of, where one is, each compared in constant
     * time: what a caller that keeps a few hashes of one owner looks a presented token up by.
     */
    static among(hashes: Iterable<Hash>, token: string): Hash | undefined;
    /** The 64 lowercase hex digits, without the prefix. */
    hex(): string;
    /** Whether this is the hash of `token`, compared in constant time. */
    holds(token: string): boolean;
    /** Whether the two are the same hash, compared in constant time. */
    equals(other: Hash): boolean;
    /** `sha256:` and the hex digits. */
    toString(): string;
    /** As `toString` writes it: a hash is no secret. */
    toJSON(): string;
}
