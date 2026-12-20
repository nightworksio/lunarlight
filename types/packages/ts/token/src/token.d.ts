import { type Random } from '../../bytes/src/index.ts';
import { Hash } from './hash.ts';
/**
 * `count` bytes from `random`, the host's own where none is given; refused as `unrandom` where it
 * had none to give: no token is made from a weaker source.
 */
export declare function drawn(random: Random | undefined, count: number): Uint8Array<ArrayBuffer>;
/**
 * A token, which opens what it was made for to whoever holds it.
 *
 * It is a `Secret`: printing, inspecting and encoding it write the redaction and never the token.
 * It leaves only through `expose`, where the caller writes it into the link or the cookie it is sent
 * in. Whoever keeps it keeps its `Hash` instead.
 */
export declare class Token {
    #private;
    /** @internal */
    constructor(token: string);
    /**
     * A token of `RANDOM_BYTES` drawn from `random`, the host's own where none is given, and nothing
     * else, in base64url: one that carries no claim, for a caller that keeps its `Hash` and finds
     * what it opens by that, such as an API token. Refused as `unrandom` where `random` had no
     * bytes to give.
     */
    static random(random?: Random): Token;
    /** The token, to write into the link or the cookie it is sent in. */
    expose(): string;
    /** The hash its owner keeps in its place. */
    hash(): Hash;
    /** The redaction. */
    redacted(): string;
    /** The redaction. */
    toString(): string;
    /** The redaction. */
    toJSON(): string;
}
