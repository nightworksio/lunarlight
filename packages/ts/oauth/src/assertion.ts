// A JWT a client signs to assert who it is, or for whom it acts (RFC 7523).

import { secondInDate, utf8 } from '@nightworksio/lunarlight-shared';
import {
    type Algorithm,
    JwtClaims,
    compact,
    jwsNameOf,
    jwtHeader,
    signingInput,
} from '@nightworksio/lunarlight-crypto';
import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

import { Failure } from './failure.ts';
import { ordered } from './form.ts';
import { type Signer, Unsigned } from './signer.ts';

/** The claims this writes itself, which {@link Assertion.claim} may not name. */
const REGISTERED: ReadonlySet<string> = new Set(['iss', 'sub', 'aud', 'iat', 'exp', 'jti']);

/** What an assertion is made of. */
interface Parts {
    readonly issuer: string;
    readonly subject: string;
    readonly audience: string;
    readonly issued: number;
    readonly lasts: number;
    readonly id: string | undefined;
    readonly keyId: string | undefined;
    readonly claims: readonly (readonly [string, string])[];
    /** The order the claims are written in, where one is named. */
    readonly order: readonly string[] | undefined;
}

/**
 * A JWT a client signs, as RFC 7523 asks of one in section 3: who issues it, whom it is about, the
 * token endpoint it is for, and when it ends.
 *
 * It is presented as a grant, {@link Grant.jwtBearer}, by a service account that acts for a user of
 * its domain; or as the client's proof, {@link Client.assertion}, in place of a secret. Its claims
 * are written in one order, with no space, so the bytes signed are the same in every language: the
 * order RFC 7523 lists them in, or the one {@link Assertion.order} names. Each method answers a new
 * assertion.
 */
export class Assertion {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /**
     * The assertion `issuer` makes about `subject`, for `audience`, issued at `at` and lasting
     * `lasts` seconds.
     *
     * For a client's proof the issuer and the subject are both its id, and the audience is the
     * token endpoint (RFC 7523, section 3). The lifetime a service takes is its own to say, and is
     * short: Google takes an hour at most.
     */
    static of(
        issuer: string,
        subject: string,
        audience: string,
        at: Date,
        lasts: number,
    ): Assertion {
        // The whole second `at` is in, counted from 1970 and rounded down, before 1970 too.
        const issued = secondInDate(at);
        return new Assertion({
            issuer,
            subject,
            audience,
            issued,
            lasts,
            id: undefined,
            keyId: undefined,
            claims: [],
            order: undefined,
        });
    }

    /** It, with the identifier `id` as its `jti`, which a service that refuses an assertion it has seen remembers it by. */
    id(id: string): Assertion {
        return new Assertion({ ...this.#parts, id });
    }

    /** It, naming the key it is signed with as `keyId`, in its header's `kid`. */
    keyId(keyId: string): Assertion {
        return new Assertion({ ...this.#parts, keyId });
    }

    /**
     * It, with the claim `name` set to the text `value`, after the claims RFC 7523 names: such as
     * the `scope` a service account asks for.
     */
    claim(name: string, value: string): Assertion {
        return new Assertion({ ...this.#parts, claims: [...this.#parts.claims, [name, value]] });
    }

    /**
     * It, writing its claims in `names`' order: those it names first, each where it is named, and
     * the rest after them in the order they are written without it. The names are those it writes
     * itself and those added with {@link Assertion.claim} alike, and a name it does not write is
     * passed over.
     *
     * A signature is made over the claims as they are written, so an order is for a caller that
     * holds the bytes it signs to a record: a service reads the claims in any order.
     * {@link Assertion.signingInput} throws `bad_setting` for an order that names a claim twice.
     */
    order(names: readonly string[]): Assertion {
        return new Assertion({ ...this.#parts, order: [...names] });
    }

    /**
     * What is signed: its header and its claims, each JSON in base64url, joined by a dot.
     *
     * The header is `alg`, `typ` as `JWT`, and `kid` where it has one. The claims are `iss`, `sub`,
     * `aud`, `iat`, `exp` and `jti` where it has one, then its own in the order they were added,
     * unless {@link Assertion.order} names another; the times in whole seconds since 1970.
     *
     * It throws `bad_setting` where the issuer, the subject or the audience is empty, a claim it
     * adds is named as one it writes itself or as another it adds, or its lifetime is no whole
     * number of seconds that is not negative, or ends past the last second a moment may be, its
     * order names a claim twice, or JWS gives the algorithm no name.
     */
    signingInput(algorithm: Algorithm): string {
        const { issuer, subject, audience, issued, lasts, id, keyId, claims, order } = this.#parts;
        const named = claims.map(([name]) => name);
        const ends = issued + lasts;
        if (
            jwsNameOf(algorithm) === undefined ||
            [issuer, subject, audience].includes('') ||
            named.some((name, at) => REGISTERED.has(name) || named.indexOf(name) !== at) ||
            order?.some((name, at) => order.indexOf(name) !== at) ||
            !Number.isSafeInteger(issued) ||
            !Number.isSafeInteger(lasts) ||
            lasts < 0 ||
            ends < EARLIEST_TIMESTAMP ||
            ends > LATEST_TIMESTAMP
        ) {
            throw new Failure('bad_setting');
        }
        const written: readonly (readonly [string, string | number])[] = [
            ['iss', issuer],
            ['sub', subject],
            ['aud', audience],
            ['iat', issued],
            ['exp', ends],
            ...(id === undefined ? [] : [['jti', id] as const]),
            ...claims,
        ];
        const payload = ordered(written, order, ([name]) => name).reduce(
            (made, [name, value]) =>
                typeof value === 'number' ? made.number(name, value) : made.text(name, value),
            new JwtClaims(),
        );
        return signingInput(utf8(jwtHeader(algorithm, keyId)), utf8(payload.written()));
    }

    /**
     * The assertion, signed by `signer` under `algorithm`: its signing input, a dot, and the
     * signature in base64url. It throws as {@link Assertion.signingInput} says, and `unsigned` where
     * the signer does not sign, with the kind of its refusal as the failure's `crypto`.
     */
    async sign(signer: Signer, algorithm: Algorithm): Promise<Secret> {
        const input = this.signingInput(algorithm);
        let signature: Uint8Array;
        try {
            signature = await signer.sign(algorithm, utf8(input));
        } catch (error) {
            // What else a signer throws may quote what it connects with, so it is not kept.
            throw new Failure('unsigned', error instanceof Unsigned ? { crypto: error.kind } : {});
        }
        return Secret.of(compact(input, signature));
    }
}
