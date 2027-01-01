// What GitLab says of an OAuth token it gave, asked with the token itself.

import {
    Credential,
    type HttpRequest,
    type HttpResponse,
    httpRequest,
} from '@nightworksio/lunarlight-http';
import { type Json, JsonNumber, JsonObject } from '@nightworksio/lunarlight-json';
import { type Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { secure } from '../address.ts';
import { MOST_ANSWER_BYTES, body, count, object, seconds, strings, text } from '../answer.ts';
import { Failure } from '../failure.ts';
import { instant } from '../granted.ts';

/** What GitLab says of a token. */
interface Said {
    readonly owner: number | undefined;
    readonly scopes: readonly string[];
    readonly expiresIn: number | undefined;
    readonly application: string | undefined;
    readonly created: Date | undefined;
}

/**
 * What GitLab's `/oauth/token/info` says of an access token
 * (<https://docs.gitlab.com/api/oauth2/#retrieve-the-token-information>): whose it is, what it may
 * do, how long it still lasts, and which application it was given to.
 *
 * It is asked with the token alone and no client's proof, so an application learns with it what a
 * token it holds is still good for. An API that is handed tokens asks {@link TokenInfo.application}
 * whose they are too: a token given to another application is as valid here as its own.
 */
export class TokenInfo {
    /**
     * The id on the instance of the account it was given for, which stays the same where its
     * username is changed. None for a token an application was given for itself.
     */
    readonly owner: number | undefined;
    /** The scopes it was granted, which may be fewer than were asked for. */
    readonly scopes: readonly string[];
    /** How many seconds it still lasts from when it was asked, where it expires at all. */
    readonly expiresIn: number | undefined;
    /** The id of the application it was given to: its `client_id`. */
    readonly application: string | undefined;
    /** When it was given. */
    readonly created: Date | undefined;

    private constructor(said: Said) {
        this.owner = said.owner;
        this.scopes = said.scopes;
        this.expiresIn = said.expiresIn;
        this.application = said.application;
        this.created = said.created;
    }

    /**
     * The request that asks `endpoint`, an instance's `tokenInfoUrl`, what `token` is, whose answer
     * {@link TokenInfo.read} reads: a `GET` that carries the token in its `Authorization`, and never
     * in its URL, which GitLab takes too and a log would keep.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, and `bad_setting`
     * where a header cannot carry the token as it is.
     */
    static request(endpoint: string, token: Secret): HttpRequest {
        const url = secure(endpoint, false, false);
        if (Credential.refusal(token.expose()) !== undefined) {
            throw new Failure('bad_setting');
        }
        return httpRequest({
            method: 'GET',
            url: SecretText.of(url),
            headers: [
                ['Accept', SecretText.of('application/json')],
                ['Authorization', Credential.of(token).under('Bearer')],
            ],
            mostBytes: MOST_ANSWER_BYTES,
        });
    }

    /**
     * What `response` says of the token.
     *
     * It throws `refused` where GitLab refuses it, named by its code: `invalid_token` for a token
     * that expired, was revoked or is none; `rate_limited` for `429` and `busy` for `503`;
     * `too_large` where the answer is longer than is read; and `malformed` where it is not what a token is described by, as where
     * it names no scopes.
     */
    static read(response: HttpResponse): TokenInfo {
        const root = object(body(response));
        const scopes = strings(root, 'scope');
        const application = root.member('application');
        if (
            scopes === undefined ||
            !(application === undefined || application instanceof JsonObject)
        ) {
            throw new Failure('malformed');
        }
        return new TokenInfo({
            owner: id(root.member('resource_owner_id')),
            scopes,
            expiresIn: seconds(root, 'expires_in'),
            application: application === undefined ? undefined : text(application, 'uid'),
            created: instant(root, 'created_at'),
        });
    }
}

/** The id `value` is, where there is one, or `malformed` where it is no whole number held exactly. */
function id(value: Json | undefined): number | undefined {
    if (value === undefined) {
        return undefined;
    }
    const read = value instanceof JsonNumber ? count(value.written) : undefined;
    if (read === undefined) {
        throw new Failure('malformed');
    }
    return read;
}
