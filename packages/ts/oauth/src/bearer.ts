// The challenge an API answers a request without a good access token with (RFC 6750, section 3).

import { Failure } from './failure.ts';
import type { ProtectedResource } from './resource.ts';

/** The status a request is answered with, by what a challenge names as wrong with it. */
const STATUSES = {
    invalid_request: 400,
    invalid_token: 401,
    insufficient_scope: 403,
} as const;

/**
 * What a challenge names as wrong with a request (RFC 6750, section 3.1): `invalid_request`, one that
 * carries two tokens or one it cannot be read from; `invalid_token`, a token that expired, was
 * revoked, is malformed or is no good for another reason; and `insufficient_scope`, a good one that
 * lacks a scope.
 */
export type BearerFault = keyof typeof STATUSES;

/** What a {@link bearerChallenge} says, each part where it is given. */
export interface BearerSays {
    /** The realm that is protected. */
    readonly realm?: string | undefined;
    /** What is wrong with the request: `Refused.fault` for a token that was refused. */
    readonly fault?: BearerFault | undefined;
    /** The scopes the request needs. */
    readonly scopes?: readonly string[] | undefined;
    /** The API, whose metadata the challenge names the place of (RFC 9728, section 5.1). */
    readonly resource?: ProtectedResource | undefined;
}

/** The status a challenge that names `fault` is answered with, and `401` with none. */
export function bearerStatus(fault?: BearerFault): number {
    return fault === undefined ? 401 : STATUSES[fault];
}

/**
 * The `Bearer` challenge an API writes into `WWW-Authenticate` (RFC 6750, section 3), which tells a
 * client what is wrong, the scope it needs, and where the API says which servers issue its tokens:
 * `realm`, `error`, `scope` and `resource_metadata`, those it is given, in that order.
 *
 * A request that carries no token at all is challenged with no fault, as section 3.1 asks: it was
 * not told a token is needed. Why a token was refused is not said beyond its fault, since an
 * `error_description` that tells a wrong audience from a wrong signature helps whoever forges one.
 *
 * It throws `bad_setting` where the realm holds a character that is not printable ASCII, or a scope
 * is empty or holds one that RFC 6749 (section 3.3) leaves out of a scope: a space, a quote or a
 * backslash.
 */
export function bearerChallenge({ realm, fault, scopes = [], resource }: BearerSays = {}): string {
    if ((realm !== undefined && !/^[ -~]*$/.test(realm)) || !scopes.every(isScope)) {
        throw new Failure('bad_setting');
    }
    const parameters = [
        ['realm', realm],
        ['error', fault],
        ['scope', scopes.length === 0 ? undefined : scopes.join(' ')],
        ['resource_metadata', resource?.metadataUrl],
    ] as const;
    const written = parameters.flatMap(([name, value]) => {
        const quoted = value?.replaceAll(/["\\]/g, String.raw`\$&`);
        return quoted === undefined ? [] : [`${name}="${quoted}"`];
    });
    return written.length === 0 ? 'Bearer' : `Bearer ${written.join(', ')}`;
}

/** Whether `scope` is one scope (RFC 6749, section 3.3): printable ASCII with no space, quote or backslash, and not empty. */
export function isScope(scope: string): boolean {
    return /^[\x21\x23-\x5b\x5d-\x7e]+$/.test(scope);
}
