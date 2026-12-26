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
export class JwtClaims {
    #members: readonly (readonly [string, string | number])[] = [];

    /** It, with the claim `name` set to the text `value`, after those it has. */
    text(name: string, value: string): JwtClaims {
        if (typeof value !== 'string') {
            throw new RangeError('a claim of a text is a string');
        }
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
        if (typeof name !== 'string') {
            throw new RangeError('a claim is named by a string');
        }
        if (this.#members.some(([named]) => named === name)) {
            throw new RangeError('a claim is named once');
        }
        const claims = new JwtClaims();
        claims.#members = [...this.#members, [name, value]];
        return claims;
    }
}

inspectedAs(JwtClaims, 'JwtClaims', (one) => one.toJSON());

/**
 * The header of a JWT signed under `algorithm`: `alg`, the algorithm's JWS name, `typ`, and `kid` as
 * `keyId` where one is given, in that order with no space. `typ` is `JWT` (RFC 7519, section 5.1)
 * unless the caller gives a type of its own for each kind of JWT (RFC 8725, section 3.11), such as
 * `invite+jwt`, by which a reader tells a token of one kind from every other its keys sign.
 *
 * An algorithm JWS gives no name is a `RangeError`, where the crate answers `None`, and so is a
 * `keyId` or a `typ` that is no string, which a caller in JavaScript may hand over.
 */
export function jwtHeader(algorithm: Algorithm, keyId?: string, typ = 'JWT'): string {
    if (keyId !== undefined && typeof keyId !== 'string') {
        throw new RangeError('a key is named by a string');
    }
    if (typeof typ !== 'string') {
        throw new RangeError('a type is a string');
    }
    const alg = jwsNameOf(algorithm);
    if (alg === undefined) {
        throw new RangeError('JWS gives the algorithm no name');
    }
    return object([
        ['alg', alg],
        ['typ', typ],
        ...(keyId === undefined ? [] : [['kid', keyId] as const]),
    ]);
}

/** The JSON object of `members`, in their order with no space, each text as `JSON.stringify` writes it. */
function object(members: readonly (readonly [string, string | number])[]): string {
    // A number is a safe integer, which JSON writes as `String` does.
    const written = members.map(
        ([name, value]) => `${JSON.stringify(name)}:${JSON.stringify(value)}`,
    );
    return `{${written.join(',')}}`;
}
