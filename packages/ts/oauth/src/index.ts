/**
 * OAuth 2.0 token requests as values, and their answers read, as the Rust crate
 * `lunarlight-oauth` writes and reads them.
 *
 * A service that is reached with a token asks for it at its token endpoint, and every grant is a
 * form posted there and a JSON object answered. What differs between services is where the
 * endpoint is and which grant and proof it takes, which the caller knows; what is the same is
 * written here once: the body, the client's proof, the answer read with a refusal named and
 * nothing it said repeated, and the token held until shortly before it ends. Nothing here names a
 * service's address, reads a clock of its own or sends by itself: the caller hands over the
 * endpoint, the clock and what sends. Where the services most callers ask publish
 * their endpoints is the entry `@nightworksio/lunarlight-oauth/vendors`.
 *
 * - {@link Grant}, the grant a token is asked for with, a device's code (RFC 8628) among them, and
 *   {@link Exchange}, a token exchange (RFC 8693). {@link Grant.request} writes it as an {@link HttpRequest} for the endpoint the
 *   caller names: its body in the order RFC 6749 lists the parameters in and the URL Standard's
 *   {@link Encoding}, or in an order and an encoding the caller names, read within a bound the
 *   caller may narrow, and with the `User-Agent` it names. {@link Grant.preview} writes the same
 *   request with every credential left empty, as a {@link Preview} that is no `HttpRequest` and that
 *   no client sends, for a caller that shows what it would send.
 * - {@link Client}, the client it is asked for by, and how it proves it.
 * - {@link Assertion}, a JWT a client or a service account signs through a {@link Signer}, such as
 *   a {@link JwkSigner}, its claims in the order RFC 7523 lists them or in one the caller names.
 * - {@link Token}, an answer read, each token a `Secret`. {@link Held} holds the access token
 *   until a margin before its end, by the `Clock` it is handed, or a token the caller read until the
 *   instant it names, and answers whether it holds one at the clock's now or at an instant the
 *   caller gives.
 * - {@link DeviceAuthorization}, the request a device that has no browser makes for a code its user
 *   enters on another device, and {@link Device}, the codes it is answered (RFC 8628).
 *   {@link Polling} reads each answer of the token endpoint until the user has answered, and how
 *   long the device waits before it asks again, longer where the service asks.
 * - {@link Revocation}, a token revoked at the service that issued it once the client has no more
 *   use for it, and the answer read (RFC 7009).
 * - {@link Authorization}, the URL a browser is sent to for a code, with its {@link State} and the
 *   challenge of its PKCE {@link Verifier}, and {@link callback}, the code it comes back with.
 * - {@link WellKnown} and {@link Metadata}: where a service publishes what it is, and that read for
 *   the issuer that was asked.
 * - {@link ProviderMetadata}, that metadata fetched and kept, as the keys are below: so a provider
 *   out of reach for a while stops no sign-in, as the kept metadata is used until its last.
 * - {@link ProviderKeys}, the keys an OpenID provider signs with (RFC 7517), fetched from the
 *   `jwks_uri` of its metadata with the `Send` it is handed, and kept: one request at a time, a least
 *   time between two whoever asks, and the kept set used until its last while no other can be
 *   fetched.
 * - {@link AccessTokens}, the JWT access tokens an API takes (RFC 9068): of the issuers it names, for
 *   its own audience, signed with an algorithm it allows by a key of {@link ProviderKeys}, which are
 *   asked for a token that could pass alone. An ID token never passes for one. {@link TokenForm} is how one
 *   issuer writes its tokens where it does not write them as RFC 9068 does, named for that issuer alone,
 *   and refused where it cannot tell an ID token apart. {@link Introspector},
 *   its opaque ones, each asked after at its issuer (RFC 7662), and the answer kept for a short time
 *   under the token's hash. Either answers an {@link AccessToken}, whom it is about and what it may
 *   do, or throws a {@link Refused}, why it is not taken; one bound to a key is no bearer token, and is
 *   refused as that.
 * - {@link ProtectedResource}, what an API says of itself (RFC 9728): the document it serves, which
 *   names the issuers of its tokens, and that read by a client for the API it asked.
 *   {@link bearerChallenge}, the `WWW-Authenticate` a request without a good token is answered with
 *   (RFC 6750): its {@link BearerFault}, the scopes it needs and where that document is.
 * - {@link Failure}, why a request cannot be written or an answer gives nothing, by its kind.
 *
 * Every URL a credential is sent to is `https`, or `http` to this machine alone, unless the caller
 * allows plain `http` to any host: `Grant.allowingHttp`, `DeviceAuthorization.allowingHttp`,
 * `Device.readAllowingHttp`, `Revocation.allowingHttp`, `Authorization.allowingHttp`,
 * `WellKnown.urlAllowingHttp`, `Metadata.readAllowingHttp`, `ProtectedResource.readAllowingHttp`, and
 * the `allowingHttp` an `Introspector` and a `ProtectedResource` are made with, for a service on a
 * network the caller trusts that serves no TLS.
 */

export { type Accepting, AccessTokens, type IssuerOfForm } from './access.ts';
export { MOST_ANSWER_BYTES } from './answer.ts';
export { Assertion } from './assertion.ts';
export {
    Authorization,
    MOST_CALLBACK_BYTES,
    MOST_CALLBACK_FIELDS,
    callback,
} from './authorization.ts';
export { type BearerFault, type BearerSays, bearerChallenge, bearerStatus } from './bearer.ts';
export { CLIENT_ASSERTION_TYPE, Client } from './client.ts';
export { Device, DeviceAuthorization, INTERVAL, Polling, SHORTEST, SLOWER } from './device.ts';
export { ENDPOINTS, LISTS, Metadata, WellKnown } from './discovery.ts';
export { type Details, Failure, type Reason } from './failure.ts';
export type { Encoding } from './form.ts';
export { DEVICE_CODE, Exchange, Grant, JWT_BEARER, TOKEN_EXCHANGE, tokenType } from './grant.ts';
export { AccessToken } from './granted.ts';
export type { Preview } from './preview.ts';
export { Held, LONGEST, MARGIN } from './held.ts';
export { type Asking, Introspector } from './introspection.ts';
export { type Keeping, ProviderKeys } from './keys.ts';
export { type KeepingMetadata, ProviderMetadata } from './kept-metadata.ts';
export type { HttpRequest, HttpResponse, Send } from '@nightworksio/lunarlight-http';
export type { Random } from '@nightworksio/lunarlight-shared';
export { DRAWN_BYTES, MOST_STATE_CHARS, MOST_VERIFIER_CHARS, State, Verifier } from './pkce.ts';
export { Refused, type RefusedKind } from './refused.ts';
export { type Described, ProtectedResource } from './resource.ts';
export { Revocation } from './revocation.ts';
export { JwkSigner, type Signer, Unsigned, type UnsignedKind } from './signer.ts';
export { Token } from './token.ts';
export { type Tell, TokenForm, type Written } from './token-form.ts';
