/**
 * OAuth 2.0 token requests as values, and their answers read, as the Rust crate
 * `lunarlight-oauth` writes and reads them.
 *
 * A service that is reached with a token asks for it at its token endpoint, and every grant is a
 * form posted there and a JSON object answered. What differs between services is where the
 * endpoint is and which grant and proof it takes, which the caller knows; what is the same is
 * written here once: the body, the client's proof, the answer read with a refusal named and
 * nothing it said repeated, and the token held until shortly before it ends. Nothing here sends a
 * request, reads a clock of its own or names a service's address: the caller hands over the
 * endpoint, the clock and the client that sends. Where the services most callers ask publish
 * their endpoints is the entry `@nightworksio/lunarlight-oauth/vendors`.
 *
 * - {@link Grant}, the grant a token is asked for with, and {@link Exchange}, a token exchange
 *   (RFC 8693). {@link Grant.request} writes it as an {@link HttpRequest} for the endpoint the
 *   caller names.
 * - {@link Client}, the client it is asked for by, and how it proves it.
 * - {@link Assertion}, a JWT a client or a service account signs through a {@link Signer}, such as
 *   a {@link JwkSigner}.
 * - {@link Token}, an answer read, each token a `Secret`. {@link Held} holds the access token
 *   until a margin before its end, by the `Clock` it is handed.
 * - {@link Authorization}, the URL a browser is sent to for a code, with its {@link State} and the
 *   challenge of its PKCE {@link Verifier}, and {@link callback}, the code it comes back with.
 * - {@link WellKnown} and {@link Metadata}: where a service publishes what it is, and that read for
 *   the issuer that was asked.
 * - {@link Failure}, why a request cannot be written or an answer gives nothing, by its kind.
 *
 * Every URL a credential is sent to is `https`, or `http` to this machine alone, unless the caller
 * allows plain `http` to any host: `Grant.allowingHttp`, `Authorization.allowingHttp`,
 * `WellKnown.urlAllowingHttp` and `Metadata.readAllowingHttp`, for a service on a network the
 * caller trusts that serves no TLS.
 */

export { MOST_ANSWER_BYTES } from './answer.ts';
export { Assertion } from './assertion.ts';
export { Authorization, callback } from './authorization.ts';
export { CLIENT_ASSERTION_TYPE, Client } from './client.ts';
export { ENDPOINTS, LISTS, Metadata, WellKnown } from './discovery.ts';
export { type Details, Failure, type Reason } from './failure.ts';
export { Exchange, Grant, JWT_BEARER, TOKEN_EXCHANGE, tokenType } from './grant.ts';
export { Held, LONGEST, MARGIN } from './held.ts';
export type { HttpRequest, HttpResponse } from './http.ts';
export {
    DRAWN_BYTES,
    MOST_STATE_CHARS,
    MOST_VERIFIER_CHARS,
    type Random,
    State,
    Verifier,
} from './pkce.ts';
export {
    ALGORITHMS,
    type Algorithm,
    JwkSigner,
    type Signer,
    Unsigned,
    type UnsignedKind,
} from './signer.ts';
export { Token } from './token.ts';
