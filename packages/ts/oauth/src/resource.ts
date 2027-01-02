// What an API says of itself, so that a client learns which servers issue its tokens: OAuth 2.0
// Protected Resource Metadata (RFC 9728).

import type { HttpRequest } from '@nightworksio/lunarlight-http';

import { parted, secure } from './address.ts';
import { body, object, strings, text } from './answer.ts';
import { isScope } from './bearer.ts';
import { fetching } from './discovery.ts';
import { Failure } from './failure.ts';
import type { HttpResponse } from './http.ts';

/** The member that lists the issuers of the API's tokens. */
const SERVERS = 'authorization_servers';

/** The ways RFC 6750 (section 2) has a token sent. */
const METHODS: ReadonlySet<string> = new Set(['header', 'body', 'query']);

/** What an API says of itself, each part where it is given. */
export interface Described {
    /** The issuers of the authorization servers whose tokens it takes. */
    readonly issuers?: readonly string[] | undefined;
    /** The scopes a client may ask for. */
    readonly scopes?: readonly string[] | undefined;
    /**
     * How it takes a token: `header`, in the `Authorization`, or `body` or `query`, which RFC 6750
     * (sections 2.2 and 2.3) advises against.
     */
    readonly methods?: readonly string[] | undefined;
    /** Its name to a person. */
    readonly name?: string | undefined;
    /**
     * Whether it and its authorization servers may be plain `http` to any host, for a network the
     * caller trusts that serves no TLS.
     */
    readonly allowingHttp?: boolean;
}

/**
 * An API that is reached with access tokens, as its metadata says it (RFC 9728): its own identifier,
 * the authorization servers whose tokens it takes, and the scopes it knows.
 *
 * The API serves {@link ProtectedResource.document} at {@link ProtectedResource.metadataUrl}, as
 * `application/json`, and names that URL in its {@link bearerChallenge}. A client that was told
 * nothing but the API's URL so learns where to ask for a token.
 */
export class ProtectedResource {
    /** Its identifier: the URL its clients know it by, and the audience of its tokens. */
    readonly resource: string;
    /**
     * Where its metadata is: `/.well-known/oauth-protected-resource` between its host and its path or
     * query, a `/` that ends the host alone taken out (RFC 9728, section 3.1).
     */
    readonly metadataUrl: string;
    /** The issuers of the authorization servers whose tokens it takes. */
    readonly issuers: readonly string[];
    /** The scopes it says it knows. */
    readonly scopes: readonly string[];
    /**
     * How it takes a token, `header`, `body` or `query`, where it says: an empty list is an API that
     * takes no bearer token (RFC 9728, section 2).
     */
    readonly methods: readonly string[] | undefined;
    /** Its name to a person, where it says one. */
    readonly name: string | undefined;

    private constructor(resource: string, described: Described) {
        const anywhere = described.allowingHttp === true;
        const [origin, tail] = parted(secure(resource, false, anywhere));
        const servers = described.issuers ?? [];
        for (const issuer of servers) {
            secure(issuer, true, anywhere, SERVERS);
        }
        this.resource = resource;
        this.metadataUrl = `${origin}/.well-known/oauth-protected-resource${tail.replace(/^\/(?=\?|$)/, '')}`;
        this.issuers = [...servers];
        this.scopes = [...(described.scopes ?? [])];
        this.methods = described.methods === undefined ? undefined : [...described.methods];
        this.name = described.name;
    }

    /**
     * The API whose identifier is `resource`, which says `described` of itself.
     *
     * It throws `bad_url` where `resource` is not `https`, or `http` on this machine, or has a login
     * or a fragment, which an identifier never has (RFC 9728, section 1.2), or where an authorization
     * server is not an issuer a credential may be sent to, naming the member; and `bad_setting` where
     * a scope is none RFC 6749 (section 3.3) writes, or a method is not one of the three RFC 6750
     * defines.
     */
    static of(resource: string, described: Described = {}): ProtectedResource {
        const made = new ProtectedResource(resource, described);
        const methods = made.methods ?? [];
        if (!made.scopes.every(isScope) || !methods.every((method) => METHODS.has(method))) {
            throw new Failure('bad_setting');
        }
        return made;
    }

    /**
     * Its metadata, as compact JSON: `resource`, `authorization_servers`, `scopes_supported`,
     * `bearer_methods_supported` and `resource_name`, each it has, in that order.
     */
    document(): string {
        // A list with nothing in it is left out (RFC 9728, section 3.2).
        const listed = (list: readonly string[] = []) => (list.length === 0 ? undefined : list);
        return JSON.stringify({
            resource: this.resource,
            [SERVERS]: listed(this.issuers),
            scopes_supported: listed(this.scopes),
            bearer_methods_supported: listed(this.methods),
            resource_name: this.name,
        });
    }

    /**
     * The request for the metadata of `resource`: a `GET` of its {@link ProtectedResource.metadataUrl}
     * that asks for JSON and reads at most {@link MOST_ANSWER_BYTES} of the answer. It throws as
     * {@link ProtectedResource.of} does.
     */
    static request(resource: string): HttpRequest {
        return fetching(ProtectedResource.of(resource).metadataUrl);
    }

    /** The same, for a `resource` that may be plain `http` to any host. */
    static requestAllowingHttp(resource: string): HttpRequest {
        return fetching(ProtectedResource.of(resource, { allowingHttp: true }).metadataUrl);
    }

    /**
     * The metadata `response` gives for `resource`, which must name it as it was written, code point
     * for code point (RFC 9728, section 3.3).
     *
     * `resource` is the identifier the metadata was asked for by, or the URL the API was asked at
     * where its challenge said where the metadata is: a challenge that leads to the metadata of
     * another API is so refused. Whether an authorization server it lists is one the client deals
     * with is the client's to say, and what such a server says of itself is read with
     * {@link Metadata.read}. `signed_metadata` is passed over, as section 2.2 allows.
     *
     * It throws `rate_limited`, `busy`, `refused` and `too_large` as {@link Token.read} answers them;
     * `malformed` where it is not one JSON object, each member once, of the types RFC 9728 gives them;
     * `wrong_resource` where it names no API or another; and `bad_url` where an authorization server
     * is not an issuer a credential may be sent to, naming the member.
     */
    static read(response: HttpResponse, resource: string): ProtectedResource {
        return ProtectedResource.#read(response, resource, false);
    }

    /** The same, taking an API and authorization servers that are plain `http` to any host. */
    static readAllowingHttp(response: HttpResponse, resource: string): ProtectedResource {
        return ProtectedResource.#read(response, resource, true);
    }

    static #read(
        response: HttpResponse,
        resource: string,
        allowingHttp: boolean,
    ): ProtectedResource {
        secure(resource, false, allowingHttp);
        const root = object(body(response));
        if (text(root, 'resource') !== resource) {
            throw new Failure('wrong_resource');
        }
        return new ProtectedResource(resource, {
            issuers: strings(root, SERVERS),
            scopes: strings(root, 'scopes_supported'),
            methods: strings(root, 'bearer_methods_supported'),
            name: text(root, 'resource_name'),
            allowingHttp,
        });
    }
}
