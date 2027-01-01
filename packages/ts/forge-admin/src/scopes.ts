// What a token's scopes are, as its forge tells them: what an application asks before it takes a
// token that may do more than it is to.
//
// GitHub names the scopes of a token in a header of every answer to it, `X-OAuth-Scopes`, so no
// answer's body is read for them
// (<https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps>). Scopes
// are what an OAuth app's token and a classic personal access token have. A GitHub App's tokens and
// a fine-grained personal access token have permissions in their place, and GitHub sends no such
// header to one: what it may do is not told, and is never read as nothing.
//
// GitLab answers a personal, project or group access token what its scopes are
// (<https://docs.gitlab.com/api/personal_access_tokens/#self-inform>), and nothing of any other
// token's. Forgejo lists a token's scopes to its account's password alone, so it tells none here.

import { type Headers, headerValues, run } from '@nightworksio/lunarlight-http';
import {
    type Api,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked, refused } from '@nightworksio/lunarlight-forge/family/answer';
import { malformed } from '@nightworksio/lunarlight-forge/family/read';
import { trimmed } from '@nightworksio/lunarlight-shared';

import { tokenIn } from './permission.ts';

/** The header GitHub names a token's scopes in. */
const SCOPES = 'X-OAuth-Scopes';

/** Printable ASCII without a space, which a scope is written in as OAuth writes one. */
const PRINTABLE = /^[!-~]+$/u;

/** What no scope holds of that: a quote and a `\`. */
const UNTAKEN = /["\\]/u;

/** What is not of a scope around one: spaces and tabs. */
const AROUND = ' \t';

/**
 * The scopes of a token, where its forge tells them.
 *
 * A token of no scopes may read what is public and nothing else, and one whose scopes are not told
 * may do anything its permissions say. A caller that refuses a token that can write takes the first
 * and not the second.
 */
export class TokenScopes {
    readonly #told: readonly string[] | undefined;

    private constructor(told: readonly string[] | undefined) {
        this.#told = told;
    }

    /** The scopes `told`, as a forge names them, or none told where they are nothing. */
    static of(told: readonly string[] | undefined): TokenScopes {
        return new TokenScopes(told);
    }

    /**
     * The scopes GitHub's answer with `headers` names, whatever the answer was to: none told where
     * it has no `X-OAuth-Scopes`.
     *
     * The header sent twice is one list, as RFC 9110 (section 5.3) has it, so a header something on
     * the way added hides none of GitHub's.
     *
     * @throws {ForgeError} `malformed` where the header is there and is no list of scopes: one
     *   between two commas is empty, or holds a space, a quote, a `\` or what is not printable
     *   ASCII, which no scope of OAuth's does (RFC 6749, section 3.3). It is never read as a token
     *   of fewer scopes
     */
    static ofGithub(headers: Headers): TokenScopes {
        const named = headerValues(headers, SCOPES);
        if (named.length === 0) {
            return new TokenScopes(undefined);
        }
        const listed = named.join(',');
        if (trimmed(listed, AROUND) === '') {
            return new TokenScopes([]);
        }
        const scopes = listed.split(',').map((scope) => trimmed(scope, AROUND));
        if (!scopes.every((scope) => PRINTABLE.test(scope) && !UNTAKEN.test(scope))) {
            throw malformed(SCOPES);
        }
        return new TokenScopes(scopes);
    }

    /**
     * The scopes, where the forge told them, in its order: none of them, for a GitHub token that was
     * given none. Nothing where the forge tells none of this token: a GitHub App's or a fine-grained
     * personal access token, whose powers are permissions; a GitLab token with granular scopes,
     * which are permissions too, or one that is no access token; or a request that carried no token.
     */
    told(): readonly string[] | undefined {
        return this.#told;
    }

    /**
     * Whether each of the token's scopes is one of `taken`, as a caller asks that lets a token do so
     * much and no more. Not where the forge told none of them.
     *
     * A scope's name says what it is good for to whoever reads the forge's documentation and to
     * nobody else, so a caller lists those it takes, and a scope the forge adds is never one of
     * them.
     */
    within(taken: readonly string[]): boolean {
        return this.#told?.every((scope) => taken.includes(scope)) ?? false;
    }
}

/** The flow that reads the scopes of its token: one request. It shows no token. */
export class ReadingScopes implements Flow<TokenScopes> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest) {
        this.#forge = forge;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} as the forge refuses the request, `unauthorized` a token it does not take
     *   or none at all among them, but for GitHub's `403` to a token that is no account's, an app
     *   installation's: its scopes are not told. `malformed` where the header, or GitLab's answer,
     *   names scopes in a way that is not read
     */
    answer(response: HttpResponse): Step<TokenScopes> {
        return { act: 'done', found: this.#read(response) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<TokenScopes> {
        return run(this, send);
    }

    #read(response: HttpResponse): TokenScopes {
        if (this.#forge === 'gitlab') {
            if (response.status === 404) {
                return TokenScopes.of(undefined);
            }
            const token = tokenIn(checked(this.#forge, response));
            // GitLab gives a token one or the other, and an older one does not name the granular
            // ones to the token itself.
            const told = token.granularScopes().length === 0 && token.scopes().length > 0;
            return TokenScopes.of(told ? token.scopes() : undefined);
        }
        if (response.status < 200 || response.status > 299) {
            const refusal = refused(this.#forge, response);
            if (refusal.kind !== 'forbidden') {
                throw refusal;
            }
        }
        return TokenScopes.ofGithub(response.headers);
    }
}

/**
 * The flow that reads the scopes of the token `api` asks with, in one request: GitHub is asked for
 * the token's account, as `login` asks, and its header alone is read; GitLab for the token itself,
 * as `tokenSelf` asks.
 *
 * A caller that has an answer of GitHub's at hand reads its header with
 * {@link TokenScopes.ofGithub}, and asks nothing more.
 *
 * @throws {ForgeError} `unsupported` on Forgejo, which tells a token nothing of its scopes
 */
export function tokenScopes(api: Api): ReadingScopes {
    const forge = api.forge();
    if (forge === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    const tail = forge === 'github' ? '/user' : '/personal_access_tokens/self';
    return new ReadingScopes(forge, api.request('GET', `${api.base()}${tail}`));
}
