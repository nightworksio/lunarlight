/**
 * Where the services most callers ask for a token publish their endpoints, and what each expects
 * that OAuth itself does not say: an entry of its own, which a caller opts into, so that the
 * package's own names no service's address.
 *
 * The engine names no service's address, and asks for none: the caller hands it the endpoint. A few
 * services are asked so often that every caller would copy the same addresses, and copying them is
 * where mistakes are made: a sovereign cloud's host, a tenant written into a path, a scope
 * Microsoft spells its own way, a forge below a path of its host. They are written here once, each
 * from the vendor's own documentation, which each item cites.
 *
 * - `microsoft`: the Microsoft identity platform in each of Microsoft's clouds, its endpoints for a
 *   `Tenant` that is checked before it is written into a path.
 * - `google`: Google's token endpoint, its issuer, and how long it lets a token and an assertion
 *   last.
 * - `forge`: where GitHub, GitLab and Forgejo are asked for a sign-in, on their public hosts and on
 *   an `Instance` of one's own, and what each expects of it.
 * - `microsoft.tokenForm`, `keycloak`, `auth0` and `okta`: how each writes the access tokens an API is
 *   handed, and what tells one from an ID token there, as a `TokenForm`.
 *
 * Nothing here sends a request or changes how an answer is read by itself: a form is handed to
 * `AccessTokens` beside the issuer it is of, and the addresses are handed to
 * `Grant.request`, `Authorization.url` and `WellKnown` like any other.
 */

export * as auth0 from './vendors/auth0.ts';
export * as forge from './vendors/forge.ts';
export * as google from './vendors/google.ts';
export * as keycloak from './vendors/keycloak.ts';
export * as microsoft from './vendors/microsoft.ts';
export * as okta from './vendors/okta.ts';
