// A JWT's header and claims, written as the bytes a token signs, as the Rust crate's
// `crypto::jws::Claims` and `jwt_header` write them.
//
// A signature is made over bytes, and a writer that orders or spaces the same claims otherwise
// signs other bytes. So they are written here with no space, each member in the order it is given
// and each text escaped as `JSON.stringify` escapes it: the bytes signed are the caller's, and the
// same in every language.

import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { type Algorithm, jwsNameOf } from './algorithm.ts';

/**
 * A JWT's claims (RFC 7519, section 4), in the order they are added. Each method answers new
 * claims.
 *
 * A claim named twice is read as the first by some readers and the last by others, so claims that
 * name one twice mean two things: a claim named again is a `RangeError` when it is added, where
 * the crate's `written` answers `None`, so that what is written is always written. Its string, its
 * JSON and what Node's
 * inspector prints show the names of its claims and nothing they say: a subject is often a person,
 * and a claim may be a credential.
 */
export class JwtClaims {
    readonly #members: readonly (readonly [string, string | number])[];

    constructor(members: readonly (readonly [string, string | number])[] = []) {
        this.#members = members;
    }

    /** It, with the claim `name` set to the text `value`, after those it has. */
    text(name: string, value: string): JwtClaims {
        return this.#with(name, value);
    }

    /**
     * It, with the claim `name` set to the whole number `value`, after those it has: such as a time,
     * in seconds since 1970, as RFC 7519's `NumericDate` counts it. A number that is no safe
     * integer is a `RangeError`: it would be written otherwise than the crate writes it.
     */
    number(name: string, value: number): JwtClaims {
        if (!Number.isSafeInteger(value)) {
            throw new RangeError('a claim of a number is a whole one, written as it is');
        }
        return this.#with(name, value);
    }

    /** Whether it has a claim named `name`. */
    has(name: string): boolean {
        return this.#members.some(([named]) => named === name);
    }

    /** The claims as a token's payload: a JSON object of each claim in the order it was added, with no space. */
    written(): string {
        return object(this.#members);
    }

    /** The names of its claims, and nothing they say. */
    toString(): string {
        return `JwtClaims { ${this.#members.map(([name]) => JSON.stringify(name)).join(', ')} }`;
    }

    /** The names of its claims, and nothing they say. */
    toJSON(): object {
        return { names: this.#members.map(([name]) => name) };
    }

    /** It, with the claim `name` set to `value`, where it has none of that name. */
    #with(name: string, value: string | number): JwtClaims {
        if (this.has(name)) {
            throw new RangeError('a claim is named once');
        }
        return new JwtClaims([...this.#members, [name, value]]);
    }
}

inspectedAs(JwtClaims, 'JwtClaims', (one) => one.toJSON());

/**
 * The header of a JWT signed under `algorithm`: `alg`, the algorithm's JWS name, `typ` as `JWT`
 * (RFC 7519, section 5.1), and `kid` as `keyId` where one is given, in that order with no space.
 * An algorithm JWS gives no name is a `RangeError`, where the crate answers `None`.
 */
export function jwtHeader(algorithm: Algorithm, keyId?: string): string {
    const alg = jwsNameOf(algorithm);
    if (alg === undefined) {
        throw new RangeError('JWS gives the algorithm no name');
    }
    return object([
        ['alg', alg],
        ['typ', 'JWT'],
        ...(keyId === undefined ? [] : [['kid', keyId] as const]),
    ]);
}

/** The JSON object of `members`, in their order with no space, each text as `JSON.stringify` writes it. */
function object(members: readonly (readonly [string, string | number])[]): string {
    const written = members.map(
        ([name, value]) =>
            `${JSON.stringify(name)}:${typeof value === 'number' ? String(value) : JSON.stringify(value)}`,
    );
    return `{${written.join(',')}}`;
}
