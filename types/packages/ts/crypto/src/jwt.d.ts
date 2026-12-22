import { type Algorithm } from './algorithm.ts';
/**
 * A JWT's claims (RFC 7519, section 4), in the order they are added. Each method answers new
 * claims, and a claim comes in through `text` or `number` alone, each of which checks it as it is
 * added, so that what is written is always written.
 *
 * A claim named twice is read as the first by some readers and the last by others, so claims that
 * name one twice mean two things: a claim named again is a `RangeError` when it is added, where
 * the crate's `written` answers `None`. A caller in JavaScript may hand over any value, so a name
 * or a text that is no string, and a number that is no safe integer, is a `RangeError` too: it
 * would be written otherwise than the crate writes it, or as no JSON at all. Its string, its JSON
 * and what Node's inspector prints show the names of its claims and nothing they say: a subject
 * is often a person, and a claim may be a credential.
 */
export declare class JwtClaims {
    #private;
    /** It, with the claim `name` set to the text `value`, after those it has. */
    text(name: string, value: string): JwtClaims;
    /**
     * It, with the claim `name` set to the whole number `value`, after those it has: such as a time,
     * in seconds since 1970, as RFC 7519's `NumericDate` counts it. A number that is no safe
     * integer is a `RangeError`: it would be written otherwise than the crate writes it.
     */
    number(name: string, value: number): JwtClaims;
    /** The claims as a token's payload: a JSON object of each claim in the order it was added, with no space. */
    written(): string;
    /** The names of its claims, and nothing they say. */
    toString(): string;
    /** The names of its claims, and nothing they say. */
    toJSON(): object;
}
/**
 * The header of a JWT signed under `algorithm`: `alg`, the algorithm's JWS name, `typ` as `JWT`
 * (RFC 7519, section 5.1), and `kid` as `keyId` where one is given, in that order with no space.
 * An algorithm JWS gives no name is a `RangeError`, where the crate answers `None`, and so is a
 * `keyId` that is no string, which a caller in JavaScript may hand over.
 */
export declare function jwtHeader(algorithm: Algorithm, keyId?: string): string;
