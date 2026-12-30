<?php

// The classes ext-lunarlight registers for `oauth`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\OAuth\`: where an issuer's metadata is published, the metadata, a
// provider's keys, and the metadata kept. The stubs of `oauth` are a file for each part of it,
// `oauth.stub.php` and `oauth-<part>.stub.php`. A plain value is a `readonly` property, which the
// extension serves by a getter, and a token, a code, a secret or an assertion leaves through a
// method alone, as a `Secret`. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\OAuth {
    use Error;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\Algorithm;
    use Lunarlight\Crypto\JwkSet;
    use Lunarlight\Crypto\Limits;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * Where the metadata of an issuer is published, by the name it has in the URL, as every
     * language names it.
     */
    enum WellKnown: string
    {
        /**
         * `OpenID` Connect Discovery 1.0, section 4: `/.well-known/openid-configuration` after the
         * issuer, its path included.
         */
        case OpenIdConfiguration = 'openid-configuration';

        /**
         * RFC 8414, section 3.1: `/.well-known/oauth-authorization-server` between the issuer's
         * host and its path.
         */
        case OAuthAuthorizationServer = 'oauth-authorization-server';

        /**
         * The URL of the metadata of `issuer`, which loses every `/` at its end first, as both
         * specifications ask.
         *
         * @throws OAuthError of `bad_url` where `issuer` is not one a credential may be sent to
         */
        public function url(string $issuer): string
        {
        }

        /**
         * The same, for an issuer that may be plain `http` to any host.
         *
         * @throws OAuthError as `url()`, but for plain `http`
         */
        public function urlAllowingHttp(string $issuer): string
        {
        }

        /**
         * A `GET` of its `url()` that asks for JSON and reads at most
         * {@see Grant::MOST_ANSWER_BYTES} of the answer, which {@see Metadata::read()} reads.
         *
         * @throws OAuthError as `url()`
         */
        public function request(string $issuer): Request
        {
        }

        /**
         * The same, of its `urlAllowingHttp()`.
         *
         * @throws OAuthError as `urlAllowingHttp()`
         */
        public function requestAllowingHttp(string $issuer): Request
        {
        }
    }

    /**
     * What an issuer publishes of itself: its endpoints, each one a credential may be sent to, and
     * what it supports. It is the service's own, published before anybody signs in, so it is shown
     * whole.
     */
    final class Metadata
    {
        /** The issuer, as it was asked for and named. */
        public readonly string $issuer;

        /** The authorization endpoint, where it is named. */
        public readonly ?string $authorizationEndpoint;

        /** The token endpoint, where it is named. */
        public readonly ?string $tokenEndpoint;

        /** Where its signing keys are published, where it says. */
        public readonly ?string $jwksUri;

        /**
         * Whether it takes a PKCE challenge of the method `S256`, as its
         * `code_challenge_methods_supported` says.
         */
        public readonly bool $pkce;

        /**
         * Whether it names itself in every authorization answer, so that
         * `Authorization::callback()` is handed the issuer (RFC 9207).
         */
        public readonly bool $issParameter;

        /**
         * Refuses to make one: only its readers do (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /**
         * The metadata `response` gives for `issuer`, which must name it as it was written, code
         * point for code point, with every endpoint it names read.
         *
         * @throws OAuthError of `busy`, `refused` and `too_large` as `Token::read()` throws them;
         *                    of `malformed` where it is not one JSON object, each member once, whose endpoints are
         *                    strings and whose lists are lists of strings; of `wrong_issuer` where it names no
         *                    issuer or another; and of `bad_url` where an endpoint read is not one a credential
         *                    may be sent to, either naming the endpoint
         * @throws Error where the response was not made by the extension
         */
        public static function read(Response $response, string $issuer): self
        {
        }

        /**
         * The same, with only the members `endpoints` names read as endpoints: `['jwks_uri']` for a
         * caller that wants the service's keys, and leaves the rest unread rather than be refused
         * for them.
         *
         * @param list<string> $endpoints
         * @throws OAuthError as `read()`, of the endpoints named alone
         */
        public static function readEndpoints(
            Response $response,
            string $issuer,
            array $endpoints,
        ): self {
        }

        /**
         * The same as `read()`, taking endpoints that are plain `http` to any host, and not to this
         * machine's alone, for a service on a network the caller trusts that serves no TLS. The
         * URLs it gives are then handed to `Grant::allowingHttp()` and
         * `Authorization::allowingHttp()`.
         *
         * @throws OAuthError as `read()`, but for plain `http`
         */
        public static function readAllowingHttp(Response $response, string $issuer): self
        {
        }

        /**
         * The same as `readEndpoints()`, taking endpoints that are plain `http` to any host.
         *
         * @param list<string> $endpoints
         * @throws OAuthError as `readEndpoints()`, but for plain `http`
         */
        public static function readEndpointsAllowingHttp(
            Response $response,
            string $issuer,
            array $endpoints,
        ): self {
        }

        /**
         * The endpoint `name`, such as `token_endpoint` or `jwks_uri`, where it is named and was
         * read.
         */
        public function endpoint(string $name): ?string
        {
        }

        /**
         * The list `name`, such as `scopes_supported`, where it is given.
         *
         * @return list<string>|null
         */
        public function supported(string $name): ?array
        {
        }
    }

    /**
     * The keys a provider signs its tokens with, fetched from the `jwks_uri` its metadata names. A
     * set is kept for as long as its answer's `Cache-Control` says, within `LEAST` and `MOST`
     * seconds, and a key it does not hold fetches it again, no sooner than `BETWEEN` seconds after
     * the last fetch, so a token naming a key nobody has cannot make every check ask the provider.
     * Where a fetch fails, the set kept is used for `LAST` seconds more. It sends nothing itself:
     * each request goes through the callable handed to `key()` and `keyOf()`. Its builders answer
     * new keys with nothing fetched yet.
     */
    final class ProviderKeys
    {
        /** The fewest seconds a set is kept, whatever its answer says. */
        public const int LEAST = 300;

        /** The most seconds a set is kept, whatever its answer says. */
        public const int MOST = 86400;

        /** How many seconds past its time a set is still used where it cannot be fetched again. */
        public const int LAST = 172800;

        /** The fewest seconds between two fetches of the set. */
        public const int BETWEEN = 30;

        /** The issuer whose keys they are. */
        public readonly string $issuer;

        /** Where they are fetched from. */
        public readonly string $jwksUri;

        /**
         * The keys of the issuer `metadata` describes, fetched from its `jwks_uri`.
         *
         * @throws OAuthError of `bad_setting` where it names no `jwks_uri`
         */
        public function __construct(Metadata $metadata)
        {
        }

        /**
         * The same keys, kept for `least` seconds at least.
         *
         * @throws ValueError where it is below zero
         */
        public function least(int $least): self
        {
        }

        /**
         * The same keys, kept for `most` seconds at most.
         *
         * @throws ValueError where it is below zero
         */
        public function most(int $most): self
        {
        }

        /**
         * The same keys, a set used `last` seconds past its time where it cannot be fetched again.
         *
         * @throws ValueError where it is below zero
         */
        public function last(int $last): self
        {
        }

        /**
         * The same keys, fetched no sooner than `between` seconds after the last fetch.
         *
         * @throws ValueError where it is below zero
         */
        public function between(int $between): self
        {
        }

        /** The same keys, their set read within `limits`. */
        public function limits(Limits $limits): self
        {
        }

        /**
         * The set of the one key a token signed under `algorithm` is checked with, named `id` where
         * its header names one, sending through `send`, a callable that takes a
         * `Lunarlight\Http\Request` and answers its `Lunarlight\Http\Response`, at the time `clock`
         * tells, or PHP's own where it is left out.
         *
         * @throws OAuthError of `unfit_key` for an algorithm of a shared key, or where the key of
         *                    that id is of another kind; of `unknown_key` where the set holds no such key; and
         *                    where the set could not be fetched and none kept has the key: of `unanswered` where
         *                    nothing answered, with what `send` threw before it; of `busy` and `refused` for a
         *                    status that is no success; of `too_large` for an answer past the limits; and of
         *                    `malformed` for one that is no key set
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *                   of another type
         */
        public function key(
            callable $send,
            Algorithm $algorithm,
            ?string $id = null,
            Clock|ClockInterface|null $clock = null,
        ): JwkSet {
        }

        /**
         * The set of the one key `token`, a JWS in the compact form, is checked with, as its header
         * names it, as `key()` finds it. The token is not checked.
         *
         * @throws OAuthError of `malformed` where it is no JWS, marks a member of its header as
         *                    critical or names no algorithm JWS registers a signature under, and as `key()` throws
         * @throws ValueError where it is not UTF-8
         */
        public function keyOf(
            callable $send,
            #[SensitiveParameter]
            Secret $token,
            Clock|ClockInterface|null $clock = null,
        ): JwkSet {
        }
    }

    /**
     * An issuer's metadata, fetched from where its `WellKnown` says. It is kept for as long as its
     * answer's `Cache-Control` says, within `LEAST` and `MOST` seconds, and fetched no sooner than
     * `BETWEEN` seconds after the last fetch. Where a fetch fails, the metadata kept is used until it
     * is `LAST` seconds old, so a provider out of reach for a while stops no sign-in. It sends nothing
     * itself: each request goes through the callable handed to `metadata()`. Its builders answer new
     * metadata with nothing fetched yet.
     */
    final class ProviderMetadata
    {
        /** The fewest seconds metadata is kept, whatever its answer says. */
        public const int LEAST = 300;

        /** The most seconds metadata is kept, whatever its answer says. */
        public const int MOST = 86400;

        /**
         * How many seconds old metadata grows before it is used no more, though none other could be
         * fetched.
         */
        public const int LAST = 604800;

        /** The fewest seconds between two fetches of the metadata. */
        public const int BETWEEN = 30;

        /** The issuer whose metadata it is. */
        public readonly string $issuer;

        /** Where it is fetched from. */
        public readonly string $url;

        /**
         * The metadata of `issuer`, published where `well_known` says, at
         * `/.well-known/openid-configuration` where it is left out.
         *
         * @throws OAuthError of `bad_url` where `issuer` is not one a credential may be sent to, or
         *                    has a query or a fragment
         */
        public function __construct(string $issuer, ?WellKnown $well_known = null)
        {
        }

        /**
         * The same metadata, kept for `least` seconds at least.
         *
         * @throws ValueError where it is below zero
         */
        public function least(int $least): self
        {
        }

        /**
         * The same metadata, kept for `most` seconds at most.
         *
         * @throws ValueError where it is below zero
         */
        public function most(int $most): self
        {
        }

        /**
         * The same metadata, used no more once it is `last` seconds old.
         *
         * @throws ValueError where it is below zero
         */
        public function last(int $last): self
        {
        }

        /**
         * The same metadata, fetched no sooner than `between` seconds after the last fetch.
         *
         * @throws ValueError where it is below zero
         */
        public function between(int $between): self
        {
        }

        /**
         * The issuer's metadata, the kept one or fetched where that is due, sending through `send`,
         * a callable that takes a `Lunarlight\Http\Request` and answers its
         * `Lunarlight\Http\Response`, at the time `clock` tells, or PHP's own where it is left out.
         *
         * @throws OAuthError where it could not be fetched and none is kept that is younger than
         *                    `LAST`: of `unanswered` where nothing answered, with what `send` threw
         *                    before it, and as `Metadata::read()` throws for the answer
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *                   of another type
         */
        public function metadata(callable $send, Clock|ClockInterface|null $clock = null): Metadata
        {
        }
    }
}
