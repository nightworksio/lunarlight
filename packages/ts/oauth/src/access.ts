// A JWT access token held to what an API accepts (RFC 9068), before any key is asked for and then by
// the key its issuer publishes.

import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type Algorithm,
    Compact,
    JwsError,
    type JwsReason,
    type Verify,
    keyOf,
} from '@nightworksio/lunarlight-crypto';
import type { Send } from '@nightworksio/lunarlight-http';

import { object, text } from './answer.ts';
import { Failure } from './failure.ts';
import { AccessToken, unbound } from './granted.ts';
import { ProviderKeys } from './keys.ts';
import { Refused, type RefusedKind } from './refused.ts';
import { TokenForm } from './token-form.ts';

/**
 * What each refusal of a JWS is of an access token. One that is not named here is a token not in its
 * form.
 */
const OF_A_JWS: Partial<Record<JwsReason, Exclude<RefusedKind, 'unchecked'>>> = {
    algorithm: 'wrong_algorithm',
    unknown_key: 'unknown_key',
    unfit_key: 'unfit_key',
    unusable_key: 'unfit_key',
    wrong_signature: 'wrong_signature',
};

/** An issuer that writes its access tokens as `form` says, and not as RFC 9068 does. */
export interface IssuerOfForm {
    /** Its keys. */
    readonly keys: ProviderKeys;
    /** How it writes them. No other issuer's are read so. */
    readonly form: TokenForm;
}

/** The JWT access tokens an API accepts. */
export interface Accepting {
    /**
     * The keys of each issuer whose tokens are taken, written as RFC 9068 has it unless a form is said
     * with them. Of two with the keys of one issuer, the first is asked.
     */
    readonly issuers: readonly (ProviderKeys | IssuerOfForm)[];
    /**
     * The names the API is known by, of which a token names one as its `aud`: its own identifier, most
     * often its URL (RFC 8707).
     */
    readonly audiences: readonly string[];
    /**
     * The algorithms a token may be signed with. One of a shared secret is never taken, though it is
     * named, since nobody publishes the secret; and with none named, no token is.
     */
    readonly algorithms: readonly Algorithm[];
    /** How many seconds the issuer's clock and this one may differ: {@link AccessTokens.LEEWAY}. */
    readonly leeway?: number;
}

/**
 * The JWT access tokens an API accepts (RFC 9068): of which issuers, for which audience, and signed
 * how.
 *
 * The API names each of these, and a token chooses none: what it says of its issuer only picks among
 * those named, its key is the one that issuer publishes ({@link ProviderKeys}) and never one it
 * carries or links to, and its algorithm is one the API takes (RFC 8725, sections 3.1 and 3.8).
 *
 * A token says it is an access token by its `typ`, `at+jwt`. An ID token does not, so none passes for
 * one, though the same issuer signed it with the same key and it is for the same audience (RFC 8725,
 * section 3.11). An issuer that writes its access tokens another way has the API say which, as a
 * {@link TokenForm}, for that issuer alone; the form then says what tells the two apart.
 */
export class AccessTokens {
    /** How many seconds the issuer's clock and this one may differ, by default: a minute. */
    static readonly LEEWAY: number = 60;

    readonly #issuers: readonly IssuerOfForm[];
    readonly #audiences: readonly string[];
    readonly #algorithms: readonly Algorithm[];
    readonly #leeway: number;

    /**
     * It throws a `RangeError` for a leeway that is negative or no number, and a {@link Failure} of
     * `bad_setting` where a form cannot tell an access token from an ID token, is of another issuer, or
     * names a claim by nothing, and where the issuer beside it is a template, as
     * `https://id.example/{tenant}` is, which is the issuer of no token.
     */
    constructor({ issuers, audiences, algorithms, leeway = AccessTokens.LEEWAY }: Accepting) {
        if (Number.isNaN(leeway) || leeway < 0) {
            throw new RangeError('a leeway is not negative');
        }
        this.#issuers = issuers.map((issuer) => {
            if (issuer instanceof ProviderKeys) {
                return { keys: issuer, form: TokenForm.RFC_9068 };
            }
            issuer.form.suits(issuer.keys.issuer);
            return { keys: issuer.keys, form: issuer.form };
        });
        this.#audiences = [...audiences];
        // A shared secret's algorithm is one no issuer publishes a key of.
        this.#algorithms = algorithms.filter((algorithm) => keyOf(algorithm) !== 'shared');
        this.#leeway = leeway;
    }

    /** The issuers named, in their order: those the API's {@link ProtectedResource} lists. */
    issuers(): readonly string[] {
        return this.#issuers.map(({ keys }) => keys.issuer);
    }

    /**
     * The access token `presented`, where it is one the API accepts at the time `clock` reads:
     * `presented` is what the request's `Authorization` carries after `Bearer`.
     *
     * Its signature is checked last, by `verify`, such as the one of
     * `@nightworksio/lunarlight-crypto-rustcrypto`: the issuer's keys are asked for with `send`, where
     * none that is kept will do, and only for a token that could pass. So a stranger has no issuer
     * asked for a token of another audience, or one that expired.
     *
     * It is rejected with a {@link Refused}, of the first of these that holds: `malformed`,
     * `wrong_algorithm`, `wrong_issuer`, `wrong_type`, `bound`, `wrong_audience`, `expired`,
     * `not_yet_valid`, `unknown_key`, `unfit_key` and `wrong_signature`; and `unchecked` where its
     * issuer's keys could not be had, as {@link ProviderKeys.key} says. It is `malformed` too where a
     * claim is not there, or is not written, as its issuer's form has it.
     */
    async check(send: Send, clock: Clock, verify: Verify, presented: string): Promise<AccessToken> {
        try {
            const read = Compact.read(presented);
            const algorithm = this.#algorithmOf(read);
            const { keys, says } = this.#claimed(read);
            says.timely(clock.now().getTime(), this.#leeway);
            const set = await keys.key(send, clock, read.keyId(), algorithm);
            await read.verify(verify, algorithm, read.key(set, algorithm));
            return says;
        } catch (error) {
            if (error instanceof JwsError) {
                throw new Refused(OF_A_JWS[error.kind] ?? 'malformed');
            }
            // What asks for the keys throws a `Failure`, and what holds the token to its rules a
            // `Refused`.
            if (error instanceof Failure) {
                throw Refused.of(error);
            }
            throw error;
        }
    }

    /** The algorithm `read` is signed with, where it is signed and the API takes it. */
    #algorithmOf(read: Compact): Algorithm {
        // One with no signature has nothing a key could check.
        if (read.signature().length === 0) {
            throw new Refused('malformed');
        }
        return read.algorithm(this.#algorithms);
    }

    /**
     * What `read` claims, and the keys of the issuer it names, with nothing of it believed yet: a claim
     * that is not written as it has to be is the token's own fault, and not an answer of its issuer's.
     */
    #claimed(read: Compact): { readonly keys: ProviderKeys; readonly says: AccessToken } {
        const root = written(() => object(read.payload()));
        // The issuer is found first, since how the rest is written is its own.
        const named = written(() => text(root, 'iss')) ?? refused('malformed');
        const { keys, form } =
            this.#issuers.find((issuer) => issuer.keys.issuer === named) ?? refused('wrong_issuer');
        if (!form.takes(read.member('typ'))) {
            throw new Refused('wrong_type');
        }
        const says = written(() => AccessToken.read(root, form));
        if (!form.tells(root, says)) {
            throw new Refused('wrong_type');
        }
        if (!says.isWhole(form)) {
            throw new Refused('malformed');
        }
        unbound(root);
        if (!says.isFor(this.#audiences) || form.isApart(says.audiences)) {
            throw new Refused('wrong_audience');
        }
        return { keys, says };
    }
}

/** What `reading` reads of a token, which is `malformed` where it cannot. */
function written<T>(reading: () => T): T {
    try {
        return reading();
    } catch {
        return refused('malformed');
    }
}

/** A refusal of `kind`, thrown. */
function refused(kind: 'malformed' | 'wrong_issuer'): never {
    throw new Refused(kind);
}
