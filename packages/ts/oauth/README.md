# @nightworksio/lunarlight-oauth

OAuth 2.0 token requests as values, and their answers read, as in the Rust
crate `lunarlight-oauth`: client credentials, a refresh token, a JWT presented
as the grant, token exchange, the authorization code with PKCE, a device's
grant, a token revoked, and discovery. An API checks the access tokens it is
sent with it.
Nothing of Node's: it runs in a Worker as it does in Node.

```ts
import { Client, Grant, Held, Token } from '@nightworksio/lunarlight-oauth';
import { Secret } from '@nightworksio/lunarlight-secret';
import { systemClock } from '@nightworksio/lunarlight-clock';

const held = new Held();
const request = Grant.clientCredentials()
    .scope('read')
    .request(
        'https://login.example/token',
        Client.basic('app', Secret.named('CLIENT_SECRET', secret)),
    );

if (held.current(systemClock) === undefined) {
    // `send` is the caller's: `fetch`, or whatever the host sends with.
    held.keep(Token.read(await send(request)), systemClock);
}
const token = held.current(systemClock)?.expose();
```

Nothing here names a service's address, reads a clock of its own or sends by
itself: the caller hands over the endpoint, the clock and what sends.

- `Grant` is the grant a token is asked for with, and `Exchange` a token
  exchange (RFC 8693). `request` writes it as an `HttpRequest` of
  `@nightworksio/lunarlight-http`, its headers a `SecretText` and its body a
  `Secret`. Its body is written in the order RFC 6749 lists the parameters
  in and as the URL Standard writes a form, unless the caller names an
  `order` or the `encoding` `unreserved`, RFC 3986's; `within` narrows the
  bound its answer is read within, and `identified` names its `User-Agent`.
  `preview` writes the same request with every credential left empty, as a
  `Preview` of plain text that is no `HttpRequest`, so no client sends it:
  for a caller that shows what it would send, holding no credential.
- `Client` is the client it is asked for by, and how it proves it: its secret
  in Basic or in the body, or a JWT in its place.
- `Assertion` is a JWT a client or a service account signs through a `Signer`,
  with an `Algorithm` of `@nightworksio/lunarlight-crypto`, which also writes
  what is signed, its claims in the order RFC 7523 lists them or in the
  `order` the caller names. `JwkSigner` signs with a JWK through
  `@nightworksio/lunarlight-crypto-rustcrypto`; the JWK is read by
  `lunarlight-crypto` when the signer is made, and one that cannot be read is
  refused there with a `KeyError`.
- `Token.read` reads an `HttpResponse`: each token a `Secret`, a refusal a
  `Failure` that names the service's code and not its words. `Held` holds the
  access token until a margin before its end, or with `keepUntil` a token the
  caller read until the instant it names; `current` answers whether it holds
  one at a clock's now, and `currentAt` at an instant the caller gives.
- `DeviceAuthorization` asks a device authorization endpoint for the codes of
  a device that has no browser, and `Device.read` reads them (RFC 8628): the
  device code, the user code and the URI that carries it each a `Secret`.
  `device.grant()` presents the device code at the token endpoint, and
  `device.polling()` reads each answer there: the `Token`, or none while the
  user has not answered, and the device waits its `interval`, longer after a
  `slow_down` and doubled by `timedOut` after a request with no answer.
- `Revocation` revokes a token (RFC 7009), and `Revocation.read` takes any
  success as done without reading its body.
- `Authorization` is the URL a browser is sent to for a code, with its `State`
  and the challenge of its PKCE `Verifier`; `callback` reads the code it comes
  back with.
- `WellKnown` and `Metadata`: where a service publishes what it is, and that
  read for the issuer that was asked: every endpoint it names held to the rule
  below, or only those the caller names (`readEndpoints`), so a service that
  names an endpoint the caller never sends to is still read.
- `ProviderMetadata` fetches an issuer's `Metadata` from where its
  `WellKnown` says, and keeps it as `ProviderKeys` keeps a set: `metadata`
  answers the kept copy, one request at a time and no sooner than thirty
  seconds after the last; the kept copy is used while none can be fetched,
  for a week, so a provider out of reach for a while stops no sign-in.
- `ProviderKeys` fetches the keys an OpenID provider signs with (RFC 7517)
  from the `jwks_uri` of its `Metadata`, with the `Send` it is handed, and
  keeps them as long as the answer's `Cache-Control` says, within a least and
  a most. `key` answers the one key a token's `kid` and algorithm name, and
  `keyOf` the one a token names itself. A key that is not held is asked for
  once more, one request at a time and no sooner than thirty seconds after
  the last; the kept set is used while none can be fetched, for two days.
- `AccessTokens` takes the JWT access tokens of an API (RFC 9068): of the
  issuers it names by their `ProviderKeys`, for its own audience, signed with
  an algorithm it allows. The keys are asked for a token that could pass
  alone, and an ID token never passes for one.
- `TokenForm` is how one issuer writes its access tokens where it does not
  write them as RFC 9068 does, handed over beside that issuer's keys. It says
  where each claim is and what tells one from an ID token, and is refused
  where nothing does.
- `Introspector` asks an issuer
  after an opaque token (RFC 7662) and keeps the answer for a short time.
  It and `AccessTokens` answer an `AccessToken`, whose `granted` asks for scopes, or throws a
  `Refused` that says why by its `kind`.
- `ProtectedResource` writes and reads what an API says of itself (RFC 9728),
  and `bearerChallenge` is the `WWW-Authenticate` a request without a good
  token is answered with (RFC 6750).
- `Failure` says why, by its `kind`, the same kinds as the Rust crate's; a URL
  refused names its `fault`, as http's `Base` does, and a refusal of
  metadata the `endpoint` it is about.

Every URL a credential is sent to is `https`, or `http` to this machine alone,
unless the caller allows plain `http` to any host with `allowingHttp`,
`urlAllowingHttp` or `readAllowingHttp`, or the option of that name.

The entry `@nightworksio/lunarlight-oauth/vendors` names the addresses of the
services most callers ask, kept apart so that a caller who needs none takes
none:

- `microsoft`: its clouds, and a tenant checked before it is written into a
  path;
- `google`;
- `forge`: an `Instance` of GitHub, GitLab or Forgejo on its public host or on
  one's own, with where a device asks for its codes, a token is revoked and, on
  GitLab, a token says what it is, which `forge.TokenInfo` reads.

`keycloak`, `auth0`, `okta` and `microsoft` have a `tokenForm`, how each writes
the access tokens of an API.

The answers are those of `vectors/oauth/`, which every implementation passes.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
