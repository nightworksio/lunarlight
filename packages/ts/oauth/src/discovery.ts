// Where a service says where its endpoints are: OpenID Connect Discovery 1.0 and OAuth 2.0
// Authorization Server Metadata (RFC 8414).

import { type HttpRequest, httpRequest } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { secure } from './address.ts';
import { MOST_ANSWER_BYTES, body, object, text } from './answer.ts';
import { Failure } from './failure.ts';
import type { HttpResponse } from './http.ts';

/** The endpoints the metadata may name, each read as a URL a credential may be sent to. */
export const ENDPOINTS = [
    'authorization_endpoint',
    'token_endpoint',
    'userinfo_endpoint',
    'jwks_uri',
    'registration_endpoint',
    'revocation_endpoint',
    'introspection_endpoint',
    'device_authorization_endpoint',
    'end_session_endpoint',
] as const;

/** The lists the metadata may give, each read as a list of strings. */
export const LISTS = [
    'scopes_supported',
    'response_types_supported',
    'grant_types_supported',
    'code_challenge_methods_supported',
    'token_endpoint_auth_methods_supported',
    'token_endpoint_auth_signing_alg_values_supported',
    'id_token_signing_alg_values_supported',
    'subject_types_supported',
    'claims_supported',
] as const;

/**
 * Where the metadata of an issuer is published: {@link WellKnown.OPENID_CONFIGURATION} or
 * {@link WellKnown.OAUTH_AUTHORIZATION_SERVER}, each named as a vector names it.
 */
export class WellKnown {
    /** OpenID Connect Discovery 1.0, section 4: `/.well-known/openid-configuration` after the issuer, its path included. */
    static readonly OPENID_CONFIGURATION: WellKnown = new WellKnown('openid-configuration');

    /** RFC 8414, section 3.1: `/.well-known/oauth-authorization-server` between the issuer's host and its path. */
    static readonly OAUTH_AUTHORIZATION_SERVER: WellKnown = new WellKnown(
        'oauth-authorization-server',
    );

    /** Its name, as it is written in the URL. */
    readonly name: 'openid-configuration' | 'oauth-authorization-server';

    private constructor(name: 'openid-configuration' | 'oauth-authorization-server') {
        this.name = name;
    }

    /**
     * The URL of the metadata of `issuer`, which loses every `/` at its end first. It throws
     * `bad_url` where `issuer` is not one a credential may be sent to, or has a query or a fragment,
     * which an issuer never has (RFC 8414, section 2).
     *
     * Both specifications have "any terminating `/`" removed before the well-known path is written
     * (OpenID Connect Discovery 1.0, section 4; RFC 8414, section 3.1), so `https://example.com/a//`
     * is asked at the same URL as `https://example.com/a`. The issuer itself is still taken as
     * written: the metadata must name it code point for code point, its `/`s included, to be read.
     */
    url(issuer: string): string {
        return this.#url(issuer, false);
    }

    /**
     * The same, for an issuer that may be plain `http` to any host, and not to this machine's
     * alone: the issuer of a service whose {@link Metadata} is read with
     * {@link Metadata.readAllowingHttp}.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     */
    urlAllowingHttp(issuer: string): string {
        return this.#url(issuer, true);
    }

    /**
     * The request for the metadata of `issuer`: a `GET` of {@link WellKnown.url} that asks for JSON
     * and reads at most {@link MOST_ANSWER_BYTES} of the answer.
     */
    request(issuer: string): HttpRequest {
        return fetching(this.url(issuer));
    }

    /** The request for the metadata of `issuer`, which may be plain `http` to any host, as {@link WellKnown.request} writes it. */
    requestAllowingHttp(issuer: string): HttpRequest {
        return fetching(this.urlAllowingHttp(issuer));
    }

    #url(issuer: string, anywhere: boolean): string {
        const secured = secure(issuer, true, anywhere);
        let end = secured.length;
        while (secured.endsWith('/', end)) {
            end -= 1;
        }
        const trimmed = secured.slice(0, end);
        if (this.name === 'openid-configuration') {
            return `${trimmed}/.well-known/openid-configuration`;
        }
        // A secure URL opens with its scheme and `://`.
        const path = trimmed.indexOf('/', trimmed.indexOf('://') + 3);
        const at = path === -1 ? trimmed.length : path;
        return `${trimmed.slice(0, at)}/.well-known/oauth-authorization-server${trimmed.slice(at)}`;
    }
}

/** A `GET` of `url` that asks for JSON and reads at most {@link MOST_ANSWER_BYTES} of the answer. */
function fetching(url: string): HttpRequest {
    return httpRequest({
        method: 'GET',
        url: SecretText.of(url),
        headers: [['Accept', SecretText.of('application/json')]],
        mostBytes: MOST_ANSWER_BYTES,
    });
}

/**
 * What a service says of itself: its issuer, its endpoints, and what it supports.
 *
 * Only an answer that names the issuer that was asked for is read (RFC 8414, section 3.3; OpenID
 * Connect Discovery 1.0, section 4.3), and only one whose endpoints that are read are each a URL a
 * credential may be sent to: every endpoint it may name, with {@link Metadata.read}, or those the
 * caller names alone, with {@link Metadata.readEndpoints}. An endpoint the caller does not send to
 * is no danger, however it is written, so a caller that asks one endpoint of a service, its keys
 * most often, reads that one and leaves the rest unread rather than be refused for them. A refusal
 * names the endpoint, {@link Failure.endpoint}, and what is wrong with its URL,
 * {@link Failure.fault}.
 */
export class Metadata {
    /** The issuer, as it was asked for and named. */
    readonly issuer: string;
    /**
     * Whether it names itself in every authorization answer, as `iss`, so that {@link callback} is
     * to be handed the issuer (RFC 9207, section 3).
     */
    readonly issParameter: boolean;
    readonly #endpoints: ReadonlyMap<string, string>;
    readonly #lists: ReadonlyMap<string, readonly string[]>;

    private constructor(
        issuer: string,
        endpoints: ReadonlyMap<string, string>,
        lists: ReadonlyMap<string, readonly string[]>,
        issParameter: boolean,
    ) {
        this.issuer = issuer;
        this.#endpoints = endpoints;
        this.#lists = lists;
        this.issParameter = issParameter;
    }

    /**
     * The metadata `response` gives for `issuer`, which must name it as it was written, code point
     * for code point.
     *
     * It throws `busy`, `refused` and `too_large` as {@link Token.read} answers them; `malformed`
     * where it is not one JSON object, each member once, whose endpoints are strings and whose
     * lists are lists of strings; `wrong_issuer` where it names no issuer or another; and `bad_url`
     * where an endpoint is not one a credential may be sent to. Either of the last two names the
     * endpoint and, for a URL, its fault.
     */
    static read(response: HttpResponse, issuer: string): Metadata {
        return Metadata.#read(response, issuer, false, ENDPOINTS);
    }

    /**
     * The metadata `response` gives for `issuer`, as {@link Metadata.read} reads it, with only the
     * members `endpoints` names read as endpoints: `['jwks_uri']` for a caller that wants the
     * service's keys alone. Any member may be named, one this package does not list among them, and
     * an endpoint that is not named is not read, so {@link Metadata.endpoint} answers nothing for
     * it. It throws as {@link Metadata.read} does, of the endpoints named alone.
     */
    static readEndpoints(
        response: HttpResponse,
        issuer: string,
        endpoints: readonly string[],
    ): Metadata {
        return Metadata.#read(response, issuer, false, endpoints);
    }

    /**
     * The same, taking endpoints that are plain `http` to any host, and not to this machine's
     * alone. The URLs it gives are then handed to {@link Grant.allowingHttp} and
     * {@link Authorization.allowingHttp}.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     */
    static readAllowingHttp(response: HttpResponse, issuer: string): Metadata {
        return Metadata.#read(response, issuer, true, ENDPOINTS);
    }

    /**
     * The same as {@link Metadata.readEndpoints}, taking endpoints that are plain `http` to any
     * host, as {@link Metadata.readAllowingHttp} takes them.
     */
    static readEndpointsAllowingHttp(
        response: HttpResponse,
        issuer: string,
        endpoints: readonly string[],
    ): Metadata {
        return Metadata.#read(response, issuer, true, endpoints);
    }

    static #read(
        response: HttpResponse,
        issuer: string,
        allowingHttp: boolean,
        named: readonly string[],
    ): Metadata {
        const root = object(body(response));
        if (text(root, 'issuer') !== issuer) {
            throw new Failure('wrong_issuer');
        }
        const endpoints = new Map<string, string>();
        for (const name of named) {
            const url = endpoints.has(name) ? undefined : root.member(name);
            if (url === undefined) {
                continue;
            }
            if (typeof url !== 'string') {
                throw new Failure('malformed', { endpoint: name });
            }
            endpoints.set(name, secure(url, false, allowingHttp, name));
        }
        const lists = new Map<string, readonly string[]>();
        for (const name of LISTS) {
            const list = root.member(name);
            if (list !== undefined) {
                if (!Array.isArray(list) || !list.every((item) => typeof item === 'string')) {
                    throw new Failure('malformed');
                }
                lists.set(name, list);
            }
        }
        const iss = root.member('authorization_response_iss_parameter_supported') ?? false;
        if (typeof iss !== 'boolean') {
            throw new Failure('malformed');
        }
        return new Metadata(issuer, endpoints, lists, iss);
    }

    /**
     * The endpoint `name`, such as `token_endpoint` or `jwks_uri`, where it is named and was read:
     * one of {@link ENDPOINTS} where {@link Metadata.read} read it, and one its caller named where
     * {@link Metadata.readEndpoints} did.
     */
    endpoint(name: string): string | undefined {
        return this.#endpoints.get(name);
    }

    /** The authorization endpoint, where it is named. */
    authorizationEndpoint(): string | undefined {
        return this.endpoint('authorization_endpoint');
    }

    /** The token endpoint, where it is named. */
    tokenEndpoint(): string | undefined {
        return this.endpoint('token_endpoint');
    }

    /** Where its signing keys are published, where it says. */
    jwksUri(): string | undefined {
        return this.endpoint('jwks_uri');
    }

    /** The list `name`, such as `scopes_supported`, where it is given: one of {@link LISTS}. */
    supported(name: string): readonly string[] | undefined {
        return this.#lists.get(name);
    }

    /**
     * Whether it takes a PKCE challenge of the method `S256`, as its
     * `code_challenge_methods_supported` says. A service that does not list it may still take it,
     * but has not said so (RFC 8414, section 2).
     */
    pkce(): boolean {
        return this.supported('code_challenge_methods_supported')?.includes('S256') ?? false;
    }
}
