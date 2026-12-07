// A JWT a client signs to assert who it is, or for whom it acts (RFC 7523).

import { utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';

import { Failure } from './failure.ts';
import { type Algorithm, type Signer, Unsigned } from './signer.ts';
import { base64url } from './text.ts';

/** The claims this writes itself, which {@link Assertion.claim} may not name. */
const REGISTERED = ['iss', 'sub', 'aud', 'iat', 'exp', 'jti'];

/** The first and the last second a moment may be: the years -9999 and 9999. */
const FIRST = -377_705_023_201;
const LAST = 253_402_207_200;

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
}

/**
 * A JWT a client signs, as RFC 7523 asks of one in section 3: who issues it, whom it is about, the
 * token endpoint it is for, and when it ends.
 *
 * It is presented as a grant, {@link Grant.jwtBearer}, by a service account that acts for a user of
 * its domain; or as the client's proof, {@link Client.assertion}, in place of a secret. Its claims
 * are written in one order, with no space, so the bytes signed are the same in every language.
 * Each method answers a new assertion.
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
        // Whole seconds since 1970, towards it.
        const issued = Math.trunc(at.getTime() / 1000) + 0;
        return new Assertion({
            issuer,
            subject,
            audience,
            issued,
            lasts,
            id: undefined,
            keyId: undefined,
            claims: [],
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
     * What is signed: its header and its claims, each JSON in base64url, joined by a dot.
     *
     * The header is `alg`, `typ` as `JWT`, and `kid` where it has one. The claims are `iss`, `sub`,
     * `aud`, `iat`, `exp` and `jti` where it has one, then its own in the order they were added; the
     * times in whole seconds since 1970.
     *
     * It throws `bad_setting` where the issuer, the subject or the audience is empty, a claim it
     * adds is named as one it writes itself or as another it adds, or its lifetime is no whole
     * number of seconds that is not negative, or ends past the last second a moment may be.
     */
    signingInput(algorithm: Algorithm): string {
        const { issuer, subject, audience, issued, lasts, id, keyId, claims } = this.#parts;
        const named = claims.map(([name]) => name);
        const ends = issued + lasts;
        if (
            [issuer, subject, audience].includes('') ||
            named.some((name, at) => REGISTERED.includes(name) || named.indexOf(name) !== at) ||
            !Number.isSafeInteger(lasts) ||
            lasts < 0 ||
            ends < FIRST ||
            ends > LAST
        ) {
            throw new Failure('bad_setting');
        }
        const header: [string, string | number][] = [
            ['alg', algorithm],
            ['typ', 'JWT'],
        ];
        if (keyId !== undefined) {
            header.push(['kid', keyId]);
        }
        const written: [string, string | number][] = [
            ['iss', issuer],
            ['sub', subject],
            ['aud', audience],
            ['iat', issued],
            ['exp', ends],
        ];
        if (id !== undefined) {
            written.push(['jti', id]);
        }
        return `${base64url(utf8(object(header)))}.${base64url(utf8(object([...written, ...claims])))}`;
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
        } catch (thrown) {
            // What else a signer throws may quote what it connects with, so it is not kept.
            throw new Failure(
                'unsigned',
                thrown instanceof Unsigned ? { crypto: thrown.kind } : {},
            );
        }
        return Secret.of(`${input}.${base64url(signature)}`);
    }
}

/**
 * A JSON object of `members`, written member by member with no space, its strings escaped as
 * `JSON.stringify` escapes them: `"` and `\` with a backslash, a control character as `\b`, `\t`,
 * `\n`, `\f`, `\r` or `\u00XX` in lower case, and every other character as it is.
 */
function object(members: readonly (readonly [string, string | number])[]): string {
    const quoted = (text: string) =>
        `"${text.replace(/["\\\u0000-\u001f]/g, (found) => {
            const named: Readonly<Record<string, string>> = {
                '"': '\\"',
                '\\': '\\\\',
                '\b': '\\b',
                '\t': '\\t',
                '\n': '\\n',
                '\f': '\\f',
                '\r': '\\r',
            };
            return named[found] ?? `\\u${found.charCodeAt(0).toString(16).padStart(4, '0')}`;
        })}"`;
    const written = members.map(
        ([name, value]) =>
            `${quoted(name)}:${typeof value === 'number' ? `${value}` : quoted(value)}`,
    );
    return `{${written.join(',')}}`;
}
