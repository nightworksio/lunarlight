# nightworksio/lunarlight-oauth

OAuth 2.0 token requests as values, and their answers read, as in the Rust
crate `lunarlight-oauth`: client credentials, a refresh token, a JWT presented
as the grant, token exchange, the authorization code with PKCE, and discovery.
PHP 8.4 with OpenSSL and sodium, and Lunarlight's `bytes`, `clock`, `crypto`
and `secret`.

```php
use Lunarlight\Clock\SystemClock;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\Token;
use Lunarlight\Secret\Secret;

$held = new Held();
$request = Grant::clientCredentials()
    ->scope('read')
    ->request('https://login.example/token', Client::basic('app', Secret::named('CLIENT_SECRET', $secret)));

$clock = new SystemClock();
if ($held->current($clock) === null) {
    // `send` is the caller's: any HTTP client.
    $held->keep(Token::read(send($request)), $clock);
}
$token = $held->current($clock)?->expose();
```

Nothing here sends a request, reads a clock of its own or names a service's
address: the caller hands over the endpoint, the clock and what sends.

- `Grant` is the grant a token is asked for with, and `Exchange` a token
  exchange (RFC 8693). `request` writes it as a `Request` of
  `nightworksio/lunarlight-http`, its headers a `SecretText` and its body a
  `Secret`.
- `Client` is the client it is asked for by, and how it proves it: its secret
  in Basic or in the body, or a JWT in its place.
- `Assertion` is a JWT a client or a service account signs through a `Signer`,
  with an `Algorithm` of `nightworksio/lunarlight-crypto`. `JwkSigner` signs
  with a JWK through `hash_hmac`, OpenSSL, and for Ed25519 the sodium of
  `nightworksio/lunarlight-crypto-rustcrypto`; the JWK is read by
  `lunarlight-crypto` when the signer is made, and one that cannot be read is
  refused there with a `KeyError`.
- `Token::read` reads a `Response` of `nightworksio/lunarlight-http`: each token a `Secret`, a refusal a
  `Failure` that names the service's code and not its words. `Held` holds the
  access token until a margin before its end.
- `Authorization` is the URL a browser is sent to for a code, with its `State`
  and the challenge of its PKCE `Verifier`; `Authorization::callback` reads the
  code it comes back with.
- `WellKnown` and `Metadata`: where a service publishes what it is, and that
  read for the issuer that was asked.
- `Failure` says why, by its `Reason`, the same kinds as the Rust crate's.

Every URL a credential is sent to is `https`, or `http` to this machine alone,
unless the caller allows plain `http` to any host with `allowingHttp`,
`urlAllowingHttp` or `readAllowingHttp`.

`Lunarlight\OAuth\Vendors` names the addresses of the services most callers
ask, kept apart from the engine, which takes them like any other address:
`Microsoft`, its clouds and a tenant checked before it is written into a path,
and `Google`.

The answers are those of `vectors/oauth/`, which every implementation passes.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
