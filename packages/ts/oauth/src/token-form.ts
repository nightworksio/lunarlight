// How an issuer writes its access tokens, where it does not write them as RFC 9068 does: what stands
// for each thing that is asked of one, and what tells one from an ID token.

import type { JsonObject } from '@nightworksio/lunarlight-json';

import { Failure } from './failure.ts';
import type { AccessToken } from './granted.ts';

/**
 * What a JWT access token's header says it is (RFC 9068, section 2.1), in any case, as a media type's
 * name is read, with `application/` before it or not (RFC 7515, section 4.1.9).
 */
const ACCESS_TOKEN = /^(?:application\/)?at\+jwt$/i;

/** What the header of any JWT may say it is (RFC 7519, section 5.1), written as freely. */
const JWT = /^(?:application\/)?jwt$/i;

/**
 * The claims that say a token is an ID token: the `nonce` of the sign-in it answers, and the hashes of
 * the token and the code it came with (OpenID Connect Core 1.0, sections 2 and 3.3.2.11).
 */
export const OF_AN_ID_TOKEN: readonly string[] = ['at_hash', 'c_hash', 'nonce'];

/**
 * The claims an ID token may make (OpenID Connect Core 1.0, sections 2, 3.3.2.11 and 5.1), the `sid`
 * of its session, and those any JWT may make (RFC 7519, section 4.1). One of them tells nobody that a
 * token is an access token.
 */
export const IN_AN_ID_TOKEN: readonly string[] = [
    'acr',
    'address',
    'amr',
    'at_hash',
    'aud',
    'auth_time',
    'azp',
    'birthdate',
    'c_hash',
    'email',
    'email_verified',
    'exp',
    'family_name',
    'gender',
    'given_name',
    'iat',
    'iss',
    'jti',
    'locale',
    'middle_name',
    'name',
    'nbf',
    'nickname',
    'nonce',
    'phone_number',
    'phone_number_verified',
    'picture',
    'preferred_username',
    'profile',
    'sid',
    'sub',
    'updated_at',
    'website',
    'zoneinfo',
];

/**
 * What tells an access token from an ID token of the same issuer:
 *
 * - `{ claim }`: it makes a claim the issuer writes into no ID token.
 * - `{ claim, text }`: that claim is `text`, where an ID token of the issuer says another.
 * - `'audience'`: it is not meant for the client it was given to. An ID token names that client in its
 *   `aud` (OpenID Connect Core 1.0, section 2), so this is for an issuer that knows an API by another
 *   name than any client's.
 */
export type Tell = 'audience' | { readonly claim: string; readonly text?: string };

/** What a {@link TokenForm} says, each part where it is not as RFC 9068 has it. */
export interface Written {
    /** The claim the token's own id is in, in place of `jti`, or `null` where a token has none. */
    readonly id?: string | null;
    /** The claim its scopes are in, in place of `scope`. */
    readonly scopes?: string;
    /** Whether the scopes are a list with a text for each, and not one text cut at each space. */
    readonly listed?: boolean;
    /**
     * The names that lead to the list of roles, the outermost first, in place of `roles`:
     * `['realm_access', 'roles']` is the `roles` of the object `realm_access`. A token without that
     * list has no roles.
     */
    readonly roles?: readonly string[];
    /** The one issuer the form is of: the keys of any other are refused with it. */
    readonly issuer?: string;
    /** The audiences whose tokens others cannot check, refused though the API names one. */
    readonly neverFor?: readonly string[];
}

/**
 * How one issuer writes its access tokens.
 *
 * RFC 9068 is how one is written unless an API says otherwise ({@link TokenForm.RFC_9068}): its `typ`
 * says it is an access token, and each claim has its place. Many a sign-in server writes them its own
 * way, with a `typ` that says no more than `JWT`, so an API that takes the tokens of one says how that
 * one writes them, for that issuer alone. The entry `@nightworksio/lunarlight-oauth/vendors` has the
 * forms of the servers most APIs meet.
 *
 * An ID token of the same issuer is signed by the same key, and its `typ` is `JWT` too. So a
 * {@link TokenForm.plain} form also says what tells an access token from it, and is refused where it
 * says nothing, or names a claim an ID token may make. A token is an access token where one
 * {@link Tell} holds, so each has to be enough alone. A token with a `nonce`, an `at_hash` or a
 * `c_hash` is taken for an ID token whatever else it says.
 *
 * A form changes nothing else: the audience, the times, the algorithm and the signature are asked of
 * every token.
 */
export class TokenForm {
    /**
     * As RFC 9068 (section 2) has it: a `typ` of `at+jwt`, the client in `client_id`, the token's id
     * in `jti`, its scopes in `scope`, cut at each space, and the roles in `roles`.
     */
    static readonly RFC_9068: TokenForm = new TokenForm('client_id', undefined, {});

    /** The claim the client is in. */
    readonly client: string;
    /** The claim the token's own id is in, where it has one. */
    readonly id: string | undefined;
    /** The claim the scopes are in. */
    readonly scopes: string;
    /** Whether the scopes are a list, and not one text cut at each space. */
    readonly listed: boolean;
    /** The names that lead to the list of roles, the outermost first. */
    readonly roles: readonly string[];
    /** What tells an access token from an ID token, and nothing where its `typ` has to. */
    readonly #tells: readonly Tell[] | undefined;
    readonly #issuer: string | undefined;
    readonly #apart: readonly string[] | undefined;

    private constructor(client: string, tells: readonly Tell[] | undefined, written: Written) {
        this.client = client;
        this.id = written.id === undefined ? 'jti' : (written.id ?? undefined);
        this.scopes = written.scopes ?? 'scope';
        this.listed = written.listed ?? false;
        this.roles = [...(written.roles ?? ['roles'])];
        this.#tells = tells === undefined ? undefined : [...tells];
        this.#issuer = written.issuer;
        this.#apart = written.neverFor === undefined ? undefined : [...written.neverFor];
    }

    /**
     * One whose `typ` is `JWT`, or is not there, and tells nothing, and whose client is in the claim
     * `client`. What tells its access tokens from ID tokens is any of `tells`, and the rest is where
     * RFC 9068 has it but for what `written` says. A token that does say `at+jwt` is read the same way.
     */
    static plain(client: string, tells: readonly Tell[], written: Written = {}): TokenForm {
        return new TokenForm(client, tells, written);
    }

    /**
     * That the tokens of `issuer` can be read by it. It throws `bad_setting` where `issuer` is a
     * template, with a `{` or a `}`, as a server that signs for many tenants publishes one, which is
     * the issuer of no token; where it is not the one the form is of; where a claim the form names has
     * no name; and where nothing it says tells an access token from an ID token.
     *
     * @internal
     */
    suits(issuer: string): void {
        const names = [this.client, this.id, this.scopes, ...this.roles];
        const tells = this.#tells;
        if (
            names.includes('') ||
            (tells !== undefined && (tells.length === 0 || !tells.every(isTelling))) ||
            (this.#issuer !== undefined && this.#issuer !== issuer) ||
            /[{}]/.test(issuer)
        ) {
            throw new Failure('bad_setting');
        }
    }

    /**
     * Whether a token whose header has `typ` may be of this form: it says it is an access token, or,
     * where the form is a plain one, a JWT or nothing.
     *
     * @internal
     */
    takes(typ: string | undefined): boolean {
        const plain = this.#tells !== undefined;
        return typ === undefined ? plain : ACCESS_TOKEN.test(typ) || (plain && JWT.test(typ));
    }

    /**
     * Whether the token whose claims are `root`, read as `says`, is an access token and no ID token.
     * One whose `typ` had to say so has said it.
     *
     * @internal
     */
    tells(root: JsonObject, says: AccessToken): boolean {
        return (
            this.#tells === undefined ||
            (OF_AN_ID_TOKEN.every((claim) => root.member(claim) === undefined) &&
                this.#tells.some((tell) => holds(tell, root, says)))
        );
    }

    /**
     * Whether one of `audiences` is one whose tokens nobody else can check.
     *
     * @internal
     */
    isApart(audiences: readonly string[]): boolean {
        return audiences.some((audience) => this.#apart?.includes(audience) === true);
    }
}

/** Whether `tell` can tell one at all: a claim an ID token may make cannot, nor one with no name. */
function isTelling(tell: Tell): boolean {
    return tell === 'audience' || (tell.claim !== '' && !IN_AN_ID_TOKEN.includes(tell.claim));
}

/** Whether `tell` holds of the claims `root`, read as `says`. */
function holds(tell: Tell, root: JsonObject, says: AccessToken): boolean {
    if (tell === 'audience') {
        const client = says.clientId ?? '';
        return client !== '' && !says.audiences.includes(client);
    }
    const said = root.member(tell.claim);
    return tell.text === undefined ? said !== undefined : said === tell.text;
}
