<?php

// The classes ext-lunarlight registers for `oauth`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\OAuth\`: what an API checks of the tokens it is handed, by itself
// and by introspection, its metadata and its challenge. The stubs of `oauth` are a file for each
// part of it, `oauth.stub.php` and `oauth-<part>.stub.php`. A plain value is a `readonly` property,
// which the extension serves by a getter, and a token, a code, a secret or an assertion leaves
// through a method alone, as a `Secret`. It is never loaded: the extension defines these classes.
// The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\OAuth {
    use DateTimeImmutable;
    use Error;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\Algorithm;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * How an issuer writes an access token, so that one is told from an ID token of the same
     * issuer, which is signed by the same keys: RFC 9068's, or one of the issuer's own, as
     * `Vendors\` names them for the services that write their own.
     */
    final class TokenForm
    {
        /**
         * Refuses to make one: only its factories do (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /**
         * As RFC 9068 (section 2) has it: a `typ` of `at+jwt`, the client in `client_id`, the
         * token's id in `jti`, its scopes in `scope`, cut at each space, and the roles in `roles`.
         */
        public static function rfc9068(): self
        {
        }

        /**
         * A form of an issuer of its own, which names the client in `client` and writes the rest as
         * RFC 9068 does, with no `typ` asked: a builder says what tells its access tokens from its
         * ID tokens.
         */
        public static function plain(string $client): self
        {
        }

        /** It, with the token's own id in `claim`, in place of `jti`. */
        public function idIn(string $claim): self
        {
        }

        /** It, for an issuer that gives a token no id of its own. */
        public function withoutId(): self
        {
        }

        /** It, with the scopes in `claim`, cut at each space. */
        public function scopesIn(string $claim): self
        {
        }

        /** It, with the scopes in `claim`, written as a list. */
        public function scopesListedIn(string $claim): self
        {
        }

        /**
         * It, with the roles in the list `path` leads to, the outermost claim first:
         * `['realm_access', 'roles']` is the `roles` of the object `realm_access`. A token without
         * that list has no roles.
         *
         * @param list<string> $path
         */
        public function rolesIn(array $path): self
        {
        }

        /**
         * It, where a token that makes the claim `claim` is an access token, as the issuer writes
         * it into no ID token.
         */
        public function toldByClaim(string $claim): self
        {
        }

        /**
         * It, where a token whose claim `claim` is `text` is an access token, as the issuer writes
         * another text there into an ID token.
         */
        public function toldByText(string $claim, string $text): self
        {
        }

        /**
         * It, where a token whose client is not among its audiences is an access token, for an
         * issuer that knows an API by another name than any client's.
         */
        public function toldByAudience(): self
        {
        }

        /** It, for `issuer` alone: the keys of any other are refused with it. */
        public function ofIssuer(string $issuer): self
        {
        }

        /**
         * It, where a token for `audience` is one nobody but its issuer can check, such as one for
         * the issuer's own API, and is refused.
         */
        public function neverFor(string $audience): self
        {
        }
    }

    /**
     * The JWT access tokens an API takes (RFC 9068): signed by the keys of an issuer it trusts
     * under an algorithm it names, for its audience, in their time, written as their issuer's form
     * has it. Each issuer's keys are fetched and kept as its `ProviderKeys` says, for this object
     * alone, through the callable handed to `check()`.
     */
    final class AccessTokens
    {
        /** How many seconds the clock of an issuer may be off by, by default. */
        public const int LEEWAY = 60;

        /**
         * The issuers whose tokens it takes, in the order they were named.
         *
         * @var list<string>
         */
        public readonly array $issuers;

        /**
         * The tokens `keys`' issuer signs under one of `algorithms`, for `audience`, written as
         * `form` has it, or as RFC 9068 has it where it is left out.
         *
         * @param list<Algorithm> $algorithms
         * @throws OAuthError of `bad_setting` where the form cannot tell an access token from an ID
         *                    token, is of another issuer, or names a claim by nothing; and where the issuer is a
         *                    template, as `https://id.example/{tenant}` is, which is the issuer of no token
         * @throws TypeError where one of `algorithms` is no `Crypto\Algorithm`
         */
        public function __construct(
            ProviderKeys $keys,
            string $audience,
            array $algorithms,
            ?TokenForm $form = null,
        ) {
        }

        /**
         * The same tokens, and those of `keys`' issuer too, written as `form` has it, or as RFC
         * 9068 has it where it is left out.
         *
         * @throws OAuthError as the constructor's
         */
        public function withIssuer(ProviderKeys $keys, ?TokenForm $form = null): self
        {
        }

        /** The same tokens, and those for `audience` too. */
        public function withAudience(string $audience): self
        {
        }

        /**
         * The same tokens, read with `leeway` seconds for a clock that is off.
         *
         * @throws ValueError where it is below zero
         */
        public function leeway(int $leeway): self
        {
        }

        /**
         * What `presented`, the token a request carried, says, once it is checked, its issuer's
         * keys fetched through `send`, a callable that takes a `Lunarlight\Http\Request` and
         * answers its `Lunarlight\Http\Response`, at the time `clock` tells, or PHP's own where it
         * is left out.
         *
         * @throws Refused that says why it is refused, as its `$kind` names it in the order it is
         *                 asked: `malformed`, `wrong_algorithm`, `wrong_issuer`, `wrong_type`, `bound`,
         *                 `wrong_audience`, `expired`, `not_yet_valid`, `unknown_key`, `unfit_key` and
         *                 `wrong_signature`; and `unchecked` where its issuer's keys could not be had, with the
         *                 `OAuthError` why as its `$unchecked`, and what `send` threw before that
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *                   of another type
         * @throws ValueError where `presented` is not UTF-8
         */
        public function check(
            callable $send,
            #[SensitiveParameter]
            Secret $presented,
            Clock|ClockInterface|null $clock = null,
        ): AccessToken {
        }
    }

    /**
     * What an access token that was taken says: who it is of and for, what it grants, and its other
     * claims. Its subject and its id name a person or a session, so each leaves through a method
     * alone and no printing shows them.
     */
    final class AccessToken
    {
        /** Its issuer, where it names one. */
        public readonly ?string $issuer;

        /**
         * Whom it is for.
         *
         * @var list<string>
         */
        public readonly array $audiences;

        /** The client it was given to, where it names one. */
        public readonly ?string $clientId;

        /** When it was issued, where it says, as a `DateTimeImmutable`. */
        public readonly ?DateTimeImmutable $issued;

        /** When it ends, where it says, as a `DateTimeImmutable`. */
        public readonly ?DateTimeImmutable $expires;

        /**
         * The scopes it grants.
         *
         * @var list<string>
         */
        public readonly array $scopes;

        /**
         * The roles it grants, where its form says where they are.
         *
         * @var list<string>
         */
        public readonly array $roles;

        /**
         * The groups it names (RFC 9068, section 2.2.3.1).
         *
         * @var list<string>
         */
        public readonly array $groups;

        /**
         * The entitlements it names (RFC 9068, section 2.2.3.1).
         *
         * @var list<string>
         */
        public readonly array $entitlements;

        /**
         * Refuses to make one: only a check does (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /** Its subject, where it names one: the person or the client it was given for. */
        public function subject(): ?string
        {
        }

        /** Its own id, where it has one: what a revocation list or a replay check knows it by. */
        public function id(): ?string
        {
        }

        /** The claim `name`, where it is text. */
        public function claim(string $name): ?string
        {
        }

        /**
         * That it grants every scope of `scopes`.
         *
         * @param list<string> $scopes
         * @throws Refused of `insufficient_scope` where it lacks one, whose `BearerChallenge`
         *                 answers `403`
         */
        public function granted(array $scopes): void
        {
        }
    }

    /**
     * The tokens an introspection endpoint answers for, asked as a client of the API's own. An
     * answer is kept for `KEEP` seconds, and one that refuses a token for `REFUSED`, at most
     * `MOST_KEPT` and `MOST_REFUSED` of them, so a token sent with each request asks the issuer
     * once for a while. Its answers are kept for this object alone, and its builders answer one
     * with nothing kept. Its client's secret is a `Secret`, which no printing shows.
     */
    final class Introspector
    {
        /** How many seconds the clock of the issuer may be off by, by default. */
        public const int LEEWAY = 60;

        /** How many seconds an answer is kept, by default. */
        public const int KEEP = 30;

        /** The most seconds an answer is kept, whatever is asked. */
        public const int LONGEST = 300;

        /** The most answers kept at once. */
        public const int MOST_KEPT = 1024;

        /** How many seconds an answer that refuses a token is kept, by default, and at most. */
        public const int REFUSED = 10;

        /** The most answers that refuse a token kept at once. */
        public const int MOST_REFUSED = 1024;

        /**
         * The tokens the introspection endpoint `endpoint` answers for, asked as `client`: the
         * `introspection_endpoint` of the issuer's `Metadata`, where it names one.
         *
         * @throws OAuthError of `bad_url` where `endpoint` is not one a credential may be sent to
         */
        public function __construct(string $endpoint, Client $client)
        {
        }

        /**
         * The same, of an endpoint that may be plain `http` to any host, as `Grant::allowingHttp()`
         * says, since the token and the client's proof can then be read on the way.
         *
         * @throws OAuthError as the constructor's, but for plain `http`
         */
        public static function newAllowingHttp(string $endpoint, Client $client): self
        {
        }

        /**
         * The same introspector, taking a token only where the answer names `issuer` as its `iss`.
         */
        public function issuer(string $issuer): self
        {
        }

        /**
         * The same introspector, taking a token only where the answer names `audience` in its
         * `aud`, or another that was named so.
         */
        public function audience(string $audience): self
        {
        }

        /**
         * The same introspector, taking a token only where it starts with `prefix`, or another that
         * was named so: any other is `malformed`, and nobody is asked after it.
         */
        public function prefix(string $prefix): self
        {
        }

        /**
         * The same introspector, reading an answer with `leeway` seconds either side of its times.
         *
         * @throws ValueError where it is below zero
         */
        public function leeway(int $leeway): self
        {
        }

        /**
         * The same introspector, keeping an answer for `keep` seconds, and never longer than
         * `LONGEST`; with none, the issuer is asked each time.
         *
         * @throws ValueError where it is below zero
         */
        public function keep(int $keep): self
        {
        }

        /**
         * The same introspector, keeping an answer that refuses a token for `keep` seconds, and
         * never longer than `REFUSED`.
         *
         * @throws ValueError where it is below zero
         */
        public function keepRefused(int $keep): self
        {
        }

        /**
         * The access token `presented`, what the request's `Authorization` carries after `Bearer`,
         * where its issuer says it is one the API accepts, at the time `clock` tells, or PHP's own
         * where it is left out: from a kept answer, or asked after through `send`, a callable that
         * takes a `Lunarlight\Http\Request` and answers its `Lunarlight\Http\Response`.
         *
         * @throws Refused of `malformed` where it is no bearer token, longer than 16 KiB, or starts
         *                 as none of the issuer's does; of `inactive`; of `bound` and `wrong_type` where the
         *                 answer's `token_type` is `DPoP` or other than `Bearer`; of `wrong_issuer`,
         *                 `wrong_audience`, `expired` and `not_yet_valid`; and of `unchecked` where the issuer
         *                 did not answer, refused the API's own credentials, answered another status than
         *                 success or what RFC 7662 does not write, with the `OAuthError` why as its
         *                 `$unchecked` and what `send` threw before that
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *                   of another type
         * @throws ValueError where `presented` is not UTF-8
         */
        public function check(
            callable $send,
            #[SensitiveParameter]
            Secret $presented,
            Clock|ClockInterface|null $clock = null,
        ): AccessToken {
        }
    }

    /**
     * What a challenge names as wrong with a request (RFC 6750, section 3.1), by its error code.
     */
    enum BearerFault: string
    {
        /**
         * The request is not one: it carries two tokens, or one it cannot be read from. It is
         * answered with `400`.
         */
        case InvalidRequest = 'invalid_request';

        /**
         * The token expired, was revoked, is malformed or is no good for another reason. It is
         * answered with `401`.
         */
        case InvalidToken = 'invalid_token';

        /** The token is good and lacks a scope. It is answered with `403`. */
        case InsufficientScope = 'insufficient_scope';
    }

    /**
     * An API that is reached with access tokens, as its metadata says it (RFC 9728): its own
     * identifier, the authorization servers whose tokens it takes, and the scopes it knows. It
     * serves `document()` at `$metadataUrl`, as `application/json`, and names that URL in its
     * `BearerChallenge`. It holds no credential.
     */
    final class ProtectedResource
    {
        /**
         * Where its metadata is: `/.well-known/oauth-protected-resource` between its host and its
         * path or query, a `/` that ends the host alone taken out (RFC 9728, section 3.1).
         */
        public readonly string $metadataUrl;

        /** Its identifier. */
        public readonly string $resource;

        /**
         * The issuers of the authorization servers whose tokens it takes.
         *
         * @var list<string>
         */
        public readonly array $authorizationServers;

        /**
         * The scopes it says it knows.
         *
         * @var list<string>
         */
        public readonly array $scopes;

        /**
         * How it takes a token, `header`, `body` or `query`, where it says: an empty list is an API
         * that takes no bearer token (RFC 9728, section 2).
         *
         * @var list<string>|null
         */
        public readonly ?array $bearerMethods;

        /** Its name to a person, where it says one. */
        public readonly ?string $name;

        /**
         * The API whose identifier is `resource`: the URL its clients know it by, and the audience
         * of its tokens.
         *
         * @throws OAuthError of `bad_url` where it is not `https`, or `http` on this machine, or
         *                    has a login or a fragment, which an identifier never has (RFC 9728, section 1.2)
         */
        public function __construct(string $resource)
        {
        }

        /**
         * The same, for an API and authorization servers that may be plain `http` to any host, as
         * `Metadata::readAllowingHttp()` says: for a network the caller trusts that serves no TLS.
         *
         * @throws OAuthError as the constructor's, but for plain `http`
         */
        public static function newAllowingHttp(string $resource): self
        {
        }

        /** The same API, taking the tokens of one more authorization server, by its issuer. */
        public function authorizationServer(string $issuer): self
        {
        }

        /** The same API, knowing one more scope a client may ask for. */
        public function scope(string $scope): self
        {
        }

        /**
         * The same API, taking a token one more way: `header`, in the `Authorization`, or `body` or
         * `query`, which RFC 6750 (sections 2.2 and 2.3) advises against.
         */
        public function bearerMethod(string $method): self
        {
        }

        /** The same API, named `name` to a person. */
        public function named(string $name): self
        {
        }

        /**
         * Its metadata, as compact JSON: `resource`, `authorization_servers`, `scopes_supported`,
         * `bearer_methods_supported` and `resource_name`, each it has, in that order.
         *
         * @throws OAuthError of `bad_url` where an authorization server is not an issuer a
         *                    credential may be sent to, naming the member; and of `bad_setting` where a scope is
         *                    none RFC 6749 (section 3.3) writes, or a method is not one of the three RFC 6750
         *                    defines
         */
        public function document(): string
        {
        }

        /**
         * The request for the metadata of `resource`: a `GET` of its `$metadataUrl` that asks for
         * JSON and reads at most `Grant::MOST_ANSWER_BYTES` of the answer.
         *
         * @throws OAuthError as the constructor's
         */
        public static function request(string $resource): Request
        {
        }

        /**
         * The same, for a `resource` that may be plain `http` to any host.
         *
         * @throws OAuthError as `newAllowingHttp()`'s
         */
        public static function requestAllowingHttp(string $resource): Request
        {
        }

        /**
         * The metadata `response` gives for `resource`, which must name it as it was written, code
         * point for code point (RFC 9728, section 3.3): the identifier the metadata was asked for
         * by, or the URL the API was asked at where its challenge said where the metadata is.
         *
         * @throws OAuthError of `busy`, `refused` and `too_large` as `Token::read()` throws them;
         *                    of `malformed` where it is not one JSON object, each member once, of the types RFC
         *                    9728 gives them; of `wrong_resource` where it names no API or another; and of
         *                    `bad_url` where an authorization server is not an issuer a credential may be sent to,
         *                    naming the member
         * @throws Error where the response was not made by the extension, which PHP never makes of
         *               a final class of it
         */
        public static function read(Response $response, string $resource): self
        {
        }

        /**
         * The same, taking an API and authorization servers that are plain `http` to any host.
         *
         * @throws OAuthError as `read()`'s, but for plain `http`
         */
        public static function readAllowingHttp(Response $response, string $resource): self
        {
        }
    }

    /**
     * The `Bearer` challenge an API writes into `WWW-Authenticate` (RFC 6750, section 3): what is
     * wrong, the scope the request needs, and where the API says which servers issue its tokens
     * (RFC 9728, section 5.1). A request that carries no token at all is challenged with no fault,
     * as section 3.1 asks.
     */
    final class BearerChallenge
    {
        /** The status its answer has: its fault's, and `401` with none. */
        public readonly int $status;

        /** The challenge that says no more than that a bearer token is needed. */
        public function __construct()
        {
        }

        /** The same challenge, naming the `realm` that is protected. */
        public function realm(string $realm): self
        {
        }

        /** The same challenge, naming what is wrong with the request. */
        public function fault(BearerFault $fault): self
        {
        }

        /**
         * The same challenge, for a token that was refused: with the fault of `Refused::$fault`,
         * and with none for one that was not checked, which no challenge answers.
         *
         * @throws Error where the refusal was not made by the extension, which PHP never makes of a
         *               final class of it
         */
        public function refused(Refused $refused): self
        {
        }

        /** The same challenge, naming one more scope the request needs. */
        public function scope(string $scope): self
        {
        }

        /** The same challenge, naming where the metadata of `resource` is. */
        public function resource(ProtectedResource $resource): self
        {
        }

        /**
         * The value of the `WWW-Authenticate` field: `realm`, `error`, `scope` and
         * `resource_metadata`, those it has, in that order.
         *
         * @throws OAuthError of `bad_setting` where the realm holds a character that is not
         *                    printable ASCII, or a scope is empty or holds one that RFC 6749 (section 3.3) leaves
         *                    out of a scope: a space, a quote or a backslash
         */
        public function header(): string
        {
        }
    }
}
