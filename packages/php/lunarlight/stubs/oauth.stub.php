<?php

// The classes ext-lunarlight registers for `oauth`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\OAuth\`; the services that write OAuth their own way are in
// `oauth-vendors.stub.php`. A plain value is a `readonly` property, which the extension serves by a
// getter, and a token, a code, a secret or an assertion leaves through a method alone, as a
// `Secret`. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\OAuth {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Error;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\Algorithm;
    use Lunarlight\Crypto\CryptoError;
    use Lunarlight\Crypto\Failure;
    use Lunarlight\Crypto\JwkSet;
    use Lunarlight\Crypto\Limits;
    use Lunarlight\Crypto\PrivateKey;
    use Lunarlight\Crypto\SharedKey;
    use Lunarlight\Http\BaseFault;
    use Lunarlight\Http\Method;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use Random\Randomizer;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * Why a request cannot be written, or an answer gives nothing to use, by the name each has in
     * every language.
     */
    enum Reason: string
    {
        /**
         * A value the caller gave cannot be sent as it is: empty where one is needed, a verifier or
         * a state of characters OAuth does not take, or a parameter given twice.
         */
        case BadSetting = 'bad_setting';

        /**
         * A URL is not one a credential may be sent to: not `https`, or `http` on another host than
         * this machine's own, with a login, a fragment, or a query where none may be, as `$fault`
         * says.
         */
        case BadUrl = 'bad_url';

        /**
         * The service answered that it would not: a status that is no success, or a success that
         * holds an error and no token.
         */
        case Refused = 'refused';

        /** The service asked to be asked again later: `429` or `503`. */
        case Busy = 'busy';

        /** The answer is longer than is read, or was dropped for being so. */
        case TooLarge = 'too_large';

        /**
         * The answer is not a JSON object read once, member by member, of the types its
         * specification gives them; or the parameters a browser was sent back with are more than
         * are read, repeat one, or hold no code.
         */
        case Malformed = 'malformed';

        /** The answer succeeded and holds no token, or no device code, that can be sent. */
        case Tokenless = 'tokenless';

        /** The answer names another issuer than the one asked. */
        case WrongIssuer = 'wrong_issuer';

        /** The metadata names another API than the one it was asked for. */
        case WrongResource = 'wrong_resource';

        /** The browser came back with another state than the one it was sent with, or with none. */
        case WrongState = 'wrong_state';

        /** The signer did not sign the assertion, as `$failure` says. */
        case Unsigned = 'unsigned';

        /** No random bytes could be drawn. */
        case Unrandom = 'unrandom';

        /**
         * Nothing answered the request for a provider's keys or after a token: the sender threw,
         * and what it threw is the throwable before it.
         */
        case Unanswered = 'unanswered';

        /** A token names a key its provider does not publish. */
        case UnknownKey = 'unknown_key';

        /**
         * The key a token names is not one for the algorithm the token is signed with, or cannot be
         * read; or the token names none, and its provider does not publish one alone.
         */
        case UnfitKey = 'unfit_key';
    }

    /**
     * Why a request cannot be written, or an answer gives nothing to use: its reason, and what the
     * service named a refusal by. Where a sender or a randomizer threw, what it threw is the
     * throwable before it.
     */
    final class OAuthError extends RuntimeException implements Explain
    {
        /** What was wrong. */
        public readonly Reason $reason;

        /** The status the service answered with, where it answered. */
        public readonly ?int $status;

        /**
         * The error code a refusal named, such as `invalid_grant`, where it named one OAuth's way:
         * a short word of lower-case letters and `_`.
         */
        public readonly ?string $code;

        /**
         * The first number of the `error_codes` some services add to a refusal, where there is one.
         */
        public readonly ?int $number;

        /**
         * How many milliseconds a busy service asked to be left alone, by its `Retry-After`, where
         * it said.
         */
        public readonly ?int $retryAfter;

        /**
         * The most bytes of an answer that were read, where it was longer: the least of the
         * request's bound and `Grant::MOST_ANSWER_BYTES`.
         */
        public readonly ?int $mostBytes;

        /**
         * What is wrong with a URL that was refused, where the reason is `bad_url`: never the URL,
         * which may hold a login.
         */
        public readonly ?BaseFault $fault;

        /**
         * The member of a service's metadata the error is about, such as `jwks_uri`, where it is
         * one: a name the caller or the crate gave, never a word of the answer.
         */
        public readonly ?string $endpoint;

        /** Why the signer did not sign, where that is what was wrong. */
        public readonly ?Failure $failure;

        private function __construct()
        {
        }

        /** What was wrong. */
        public function reason(): Reason
        {
        }

        /** What was wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(\Lunarlight\Problem\Code $code): Problem
        {
        }
    }

    /**
     * Why an access token is not taken, by the name each has in every language. Each but the last
     * is the token's own fault.
     */
    enum RefusedKind: string
    {
        /**
         * It is not in its form: no JWS in the compact form, one whose header marks a member as
         * critical, claims that are no JSON object, one that names a member twice, lacks a claim
         * RFC 9068 requires or has one of another type; or a text that is no bearer token.
         */
        case Malformed = 'malformed';

        /**
         * It does not say it is an access token: its `typ` is not `at+jwt`, as an ID token's is
         * not, or nothing its issuer's `TokenForm` names tells it from an ID token; or its issuer
         * says it is of another type.
         */
        case WrongType = 'wrong_type';

        /** It is signed with an algorithm the API does not take. */
        case WrongAlgorithm = 'wrong_algorithm';

        /** It is of no issuer the API names, or its issuer does not say so. */
        case WrongIssuer = 'wrong_issuer';

        /**
         * It is bound to a key, by a `cnf` or as a `DPoP` token (RFC 9449), and so is no bearer
         * token.
         */
        case Bound = 'bound';

        /** It is not meant for the API. */
        case WrongAudience = 'wrong_audience';

        /** It has expired. */
        case Expired = 'expired';

        /** It is not valid yet, or was issued in the future. */
        case NotYetValid = 'not_yet_valid';

        /** It names a key its issuer does not publish. */
        case UnknownKey = 'unknown_key';

        /** The key it names is not one for its algorithm, or cannot be used. */
        case UnfitKey = 'unfit_key';

        /** Its signature is not its key's. */
        case WrongSignature = 'wrong_signature';

        /**
         * Its issuer says it is not active: it expired, was revoked, or is none the issuer knows
         * (RFC 7662, section 2.2).
         */
        case Inactive = 'inactive';

        /** It is good, and lacks a scope that was asked for. */
        case InsufficientScope = 'insufficient_scope';

        /**
         * It could not be checked, as `$unchecked` says: the API answers that it cannot serve the
         * request, and not that the token is bad.
         */
        case Unchecked = 'unchecked';
    }

    /**
     * Why an access token is not taken. Whoever presented it is told what `$fault` says; which kind
     * it was is for the API's log. One that could not be checked has the `OAuthError` that says why
     * before it.
     */
    final class Refused extends RuntimeException implements Explain
    {
        /** Why it is not taken. */
        public readonly RefusedKind $kind;

        /**
         * What the API's challenge names as wrong (RFC 6750, section 3.1): nothing for a token that
         * was not checked, whose request is answered with a server's error and no challenge.
         */
        public readonly ?BearerFault $fault;

        /**
         * Why it could not be checked, where it could not: the `OAuthError` of the request for its
         * issuer's keys, or of the issuer asked after it.
         */
        public readonly ?OAuthError $unchecked;

        private function __construct()
        {
        }

        /**
         * Why it is not taken, in `snake_case`: the name of the kind, the same in every language.
         */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(\Lunarlight\Problem\Code $code): Problem
        {
        }
    }

    /**
     * The client a token is asked for by: its id, and how it proves it. Which proof a service takes
     * is the service's to say, and its metadata lists them as
     * `token_endpoint_auth_methods_supported`. Its secret or its assertion is a `Secret`, which no
     * printing shows, and a secret bound to hosts holds every request it is written into to them.
     */
    final class Client
    {
        /** What a client assertion is, to the token endpoint (RFC 7523, section 2.2). */
        public const string CLIENT_ASSERTION_TYPE = 'urn:ietf:params:oauth:client-assertion-type:jwt-bearer';

        /** Its id, where it names one. */
        public readonly ?string $id;

        /**
         * Refuses to make one: only its factories do (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /**
         * A public client, which has no secret and names itself by `id` (RFC 6749, section 3.2.1).
         */
        public static function public(string $id): self
        {
        }

        /**
         * No client: the grant proves enough on its own, as a JWT-bearer grant may (RFC 7523,
         * section 3).
         */
        public static function unnamed(): self
        {
        }

        /**
         * The client `id`, sending `secret` in the `Authorization` header as HTTP Basic
         * (`client_secret_basic`). Each is form-encoded before they are joined, as RFC 6749 asks in
         * section 2.3.1.
         *
         * @throws ValueError where the secret is not UTF-8
         */
        public static function basic(
            string $id,
            #[SensitiveParameter]
            Secret $secret,
        ): self {
        }

        /**
         * The client `id`, sending `secret` in the body (`client_secret_post`).
         *
         * @throws ValueError where the secret is not UTF-8
         */
        public static function post(
            string $id,
            #[SensitiveParameter]
            Secret $secret,
        ): self {
        }

        /**
         * The client proving itself by `assertion`, a JWT (`private_key_jwt`, `client_secret_jwt`,
         * or a token another party issued it, which a federated credential trusts), named `id`
         * where it names itself.
         *
         * @throws ValueError where the assertion is not UTF-8
         */
        public static function assertion(
            #[SensitiveParameter]
            Secret $assertion,
            ?string $id = null,
        ): self {
        }
    }

    /**
     * The types of token a token exchange names (RFC 8693, section 3). Only its constants are read.
     */
    final class TokenType
    {
        /** An OAuth 2.0 access token. */
        public const string ACCESS_TOKEN = 'urn:ietf:params:oauth:token-type:access_token';

        /** An OAuth 2.0 refresh token. */
        public const string REFRESH_TOKEN = 'urn:ietf:params:oauth:token-type:refresh_token';

        /** An `OpenID` Connect ID token. */
        public const string ID_TOKEN = 'urn:ietf:params:oauth:token-type:id_token';

        /** A SAML 1.1 assertion, in base64url. */
        public const string SAML1 = 'urn:ietf:params:oauth:token-type:saml1';

        /** A SAML 2.0 assertion, in base64url. */
        public const string SAML2 = 'urn:ietf:params:oauth:token-type:saml2';

        /** A JWT, such as the token a CI job is given for a federated credential. */
        public const string JWT = 'urn:ietf:params:oauth:token-type:jwt';

        private function __construct()
        {
        }
    }

    /**
     * What a token exchange presents and asks for (RFC 8693, section 2.1): a CI job's own token,
     * exchanged at a security token service for an access token a workload identity provider trusts
     * it for, is one. Each token it presents is a `Secret`.
     */
    final class Exchange
    {
        /**
         * An exchange of `subject`, a token of the type `subjectType`, one of `TokenType`'s.
         *
         * @throws ValueError where the token is not UTF-8
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $subject,
            string $subject_type,
        ) {
        }

        /**
         * The same exchange, presenting `actor`, of the type `actorType`, as the party that acts
         * for the subject.
         *
         * @throws ValueError where the token is not UTF-8
         */
        public function actor(
            #[SensitiveParameter]
            Secret $actor,
            string $actor_type,
        ): self {
        }
    }

    /**
     * How a form's names and values are written, by the name each has in every language. A server
     * decodes either alike; which one a request is written in matters to a caller that holds the
     * bytes it sends to a record, or signs them.
     */
    enum Encoding: string
    {
        /**
         * As the URL Standard writes a form: ASCII letters, digits and `*-._` kept, a space as `+`,
         * and every other byte as `%XX`, `~` among them.
         */
        case Form = 'form';

        /**
         * As RFC 3986 writes a part of a URL (section 2.3): ASCII letters, digits and `-._~` kept,
         * and every other byte as `%XX`, a space as `%20` and `*` among them.
         */
        case Unreserved = 'unreserved';
    }

    /**
     * A grant presented at a token endpoint, with the parameters it adds. Its body is written in
     * the order RFC 6749 and its extensions list the parameters in, the grant's first and the
     * client's last, in `Encoding::Form`, unless `order()` and `encoding()` name another. Every
     * credential it carries is a `Secret`, so a dump shows none of them.
     */
    final class Grant
    {
        /** The grant a JWT is presented as (RFC 7523, section 2.1). */
        public const string JWT_BEARER = 'urn:ietf:params:oauth:grant-type:jwt-bearer';

        /**
         * The grant a device is given a token by once its user approved it (RFC 8628, section 3.4).
         */
        public const string DEVICE_CODE = 'urn:ietf:params:oauth:grant-type:device_code';

        /** The grant one token is exchanged for another by (RFC 8693, section 2.1). */
        public const string TOKEN_EXCHANGE = 'urn:ietf:params:oauth:grant-type:token-exchange';

        /** The most bytes of a token endpoint's or a provider's answer that are read. */
        public const int MOST_ANSWER_BYTES = 65536;

        /**
         * Refuses to make one: only its factories do (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /** The client credentials grant: a token for the client itself (RFC 6749, section 4.4). */
        public static function clientCredentials(): self
        {
        }

        /**
         * A refresh token, for a new access token (RFC 6749, section 6).
         *
         * @throws ValueError where the token is not UTF-8
         */
        public static function refresh(
            #[SensitiveParameter]
            Secret $token,
        ): self {
        }

        /**
         * A JWT presented as the grant itself (RFC 7523, section 2.1), such as a service account's
         * signed `Assertion`.
         *
         * @throws ValueError where the assertion is not UTF-8
         */
        public static function jwtBearer(
            #[SensitiveParameter]
            Secret $assertion,
        ): self {
        }

        /**
         * The code a browser came back with (RFC 6749, section 4.1.3), with the `redirect_uri`
         * the authorization request sent, where it sent one, and the verifier whose challenge it
         * sent (RFC 7636, section 4.5).
         *
         * @throws ValueError where the code is not UTF-8
         */
        public static function authorizationCode(
            #[SensitiveParameter]
            Secret $code,
            ?string $redirect_uri = null,
            ?Verifier $verifier = null,
        ): self {
        }

        /**
         * The device code a device authorization answered with, presented once its user approved it
         * (RFC 8628, section 3.4), as `Device::grant()` presents it.
         *
         * @throws ValueError where the code is not UTF-8
         */
        public static function deviceCode(
            #[SensitiveParameter]
            Secret $code,
        ): self {
        }

        /** A token exchange (RFC 8693, section 2.1). */
        public static function tokenExchange(Exchange $exchange): self
        {
        }

        /**
         * A grant of a type no factory here names, such as a SAML 2.0 bearer's, with its own
         * parameters added by `with()`.
         */
        public static function extension(string $grant_type): self
        {
        }

        /**
         * The same grant, asking for a token for the resource `uri`; a token exchange may name
         * several (RFC 8693, section 2.1; RFC 8707).
         */
        public function resource(string $uri): self
        {
        }

        /**
         * The same grant, asking for a token for `audience`; a token exchange may name several (RFC
         * 8693, section 2.1).
         */
        public function audience(string $audience): self
        {
        }

        /** The same grant, asking for `scope`: the scopes, joined by spaces. */
        public function scope(string $scope): self
        {
        }

        /**
         * The same grant, asking for a token of `tokenType`, one of `TokenType`'s (RFC 8693,
         * section 2.1).
         */
        public function requestedTokenType(string $token_type): self
        {
        }

        /**
         * The same grant, with the parameter `name` set to `value`: one a service asks for that
         * OAuth does not define.
         */
        public function with(string $name, string $value): self
        {
        }

        /**
         * The same grant, with the parameter `name` set to the credential `value`, which is shown
         * nowhere.
         *
         * @throws ValueError where the credential is not UTF-8
         */
        public function withSecret(
            string $name,
            #[SensitiveParameter]
            Secret $value,
        ): self {
        }

        /**
         * The same grant, written for a token endpoint that may be plain `http` to any host, and
         * not to this machine's alone: a choice to send the credential where whoever is on the way
         * can read it, for a service on a network the caller trusts that serves no TLS. A login, a
         * fragment and any other scheme are refused all the same.
         */
        public function allowingHttp(): self
        {
        }

        /**
         * The same grant, writing its body's parameters in `names`' order: those it names first,
         * each where it is named, and the rest after them in the order they are written without it.
         * A name the body does not send is passed over; `request()` refuses an order that names a
         * parameter twice.
         *
         * @param list<string> $names
         */
        public function order(array $names): self
        {
        }

        /**
         * The same grant, writing its body, and the client's id and secret where it sends them in
         * HTTP Basic, in `encoding`.
         */
        public function encoding(Encoding $encoding): self
        {
        }

        /**
         * The same grant, reading no more than `bytes` of the answer, nor more than
         * `MOST_ANSWER_BYTES`, which `Token::read()` reads at most.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public function within(int $bytes): self
        {
        }

        /**
         * The same grant, saying who sends it by its `User-Agent`, `agent`. `request()` refuses one
         * that is empty, holds a control character but a tab or a character past ASCII, or has
         * white space at an end.
         */
        public function identified(string $agent): self
        {
        }

        /**
         * The request that presents it at the token endpoint `endpoint` as `client`: a `POST` of a
         * form, which carries credentials and so is sealed, asking for JSON and reading at most
         * `MOST_ANSWER_BYTES` of the answer, or less where `within()` says. Its headers are the
         * `User-Agent` where `identified()` names one, the `Content-Type`, the `Accept` and the
         * client's `Authorization` where it sends one, in that order. The caller's own client sends
         * it.
         *
         * @throws OAuthError of `bad_url` where `endpoint` is not one a credential may be sent to,
         *     plain `http` elsewhere than this machine among them unless `allowingHttp()` allows
         *     it, and of `bad_setting` where a value is empty, a parameter is named twice, its own
         *     and the client's together, the order names one twice, or the agent cannot be sent
         */
        public function request(string $endpoint, Client $client): Request
        {
        }

        /**
         * The request `request()` writes, with every credential it carries left empty, as a
         * `Preview`, which no client sends: for a caller that shows what it would send, as a dry
         * run does.
         *
         * @throws OAuthError as `request()`, but for an empty credential
         */
        public function preview(string $endpoint, Client $client): Preview
        {
        }
    }

    /**
     * A request as `Grant::request()`, `DeviceAuthorization::request()` or `Revocation::request()`
     * writes it, with every credential it carries left empty: a refresh token, an assertion, a code
     * and its verifier, a device code, a token exchanged or revoked, a client's secret or assertion
     * in the body, and its secret in HTTP Basic, which carries the client's id and an empty
     * password. It is no `Request`, so no client sends it, and it holds no credential, so it is
     * shown as it is.
     */
    final class Preview
    {
        /** Its method: `POST`, as every request's here. */
        public readonly Method $method;

        /** The endpoint it is for, as the caller wrote it, its query with it. */
        public readonly string $url;

        /**
         * Its headers, each a list of its name and its value, in the order the request writes them.
         *
         * @var list<array{string, string}>
         */
        public readonly array $headers;

        /** Its body, the form. */
        public readonly string $body;

        /**
         * Refuses to make one: only the extension does (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }
    }

    /**
     * A token a token endpoint gave (RFC 6749, section 5.1; RFC 8693, section 2.2.1). Every token
     * in it is a `Secret`, named by the member it was read from, and leaves through a method alone,
     * so a token shown anywhere is shown as `[REDACTED:access_token]`.
     */
    final class Token
    {
        /**
         * How the access token is sent, as the service names it: `Bearer` most often, in any case
         * (RFC 6749, section 5.1).
         */
        public readonly ?string $tokenType;

        /**
         * How many seconds the access token lasts from when it was answered, where the service
         * said. A negative lifetime is none.
         */
        public readonly ?int $expiresIn;

        /**
         * The scopes the token was given, joined by spaces, where the service said: it says so
         * where they differ from those asked for.
         */
        public readonly ?string $scope;

        /** The type of the token a token exchange issued (RFC 8693, section 2.2.1). */
        public readonly ?string $issuedTokenType;

        /**
         * Refuses to make one: only `read()` does (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /**
         * The token `response` gives. A success that holds an `error` and no `access_token` is a
         * refusal, as some services answer one with `200`, and a member whose value is `null` is
         * read as absent.
         *
         * @throws OAuthError of `busy` for `429` and `503`; of `refused` for any other status that
         *     is no success, or a success that names an error; of `too_large` where the body is
         *     longer than `Grant::MOST_ANSWER_BYTES` or was dropped for being so; of `malformed`
         *     where it is not one JSON object, each member once, of the types RFC 6749 gives them;
         *     and of `tokenless` where it holds no `access_token`, or one that cannot be sent in a
         *     header
         * @throws Error where the response was not made by the extension, which PHP never makes of
         *     a final class of it
         */
        public static function read(Response $response): self
        {
        }

        /** The access token. */
        public function accessToken(): Secret
        {
        }

        /** The refresh token, where one was given and is not empty. */
        public function refreshToken(): ?Secret
        {
        }

        /**
         * The ID token of `OpenID` Connect, where one was given and is not empty, as it came:
         * checking its signature and its claims is the reader of JWTs' work.
         */
        public function idToken(): ?Secret
        {
        }
    }

    /**
     * The access token the last request gave, held until a margin before it ends, so a request that
     * is slow to arrive, or a clock a little behind the service's, never sends one that has ended.
     * One that lasts no longer than the margin, or whose end was not said, is sent once and not
     * held. It is held in memory alone, and no printing shows it. Several callers may share one:
     * each that finds none asks for one, and the last kept is held.
     */
    final class Held
    {
        /** How many seconds before its end a token is no longer sent, by default. */
        public const int MARGIN = 300;

        /**
         * The most seconds a token is held, by default, whatever it says it lasts: an hour, as long
         * as most services let one last.
         */
        public const int LONGEST = 3600;

        /**
         * Nothing held, letting a token go `margin` seconds before its end, `MARGIN` where it is
         * left out, and holding one for at most `longest` seconds from when it is kept, `LONGEST`
         * where it is left out.
         *
         * @throws ValueError where either is below zero
         */
        public function __construct(?int $margin = null, ?int $longest = null)
        {
        }

        /**
         * The access token it holds at the time `clock` tells, a `Lunarlight\Clock\Clock` or a
         * PSR-20 clock, or PHP's own where it is left out, where it holds one still to be sent
         * then.
         *
         * @throws TypeError for a clock of another type, and what its `now()` throws
         */
        public function current(Clock|ClockInterface|null $clock = null): ?Secret
        {
        }

        /**
         * The access token it holds at `now`, a `DateTimeInterface`, where it holds one still to be
         * sent then. A token is sent until the instant it is let go at, and not at that instant.
         *
         * @throws TypeError where `now` is no date the engines read
         */
        public function currentAt(DateTimeInterface $now): ?Secret
        {
        }

        /**
         * It, holding `token`'s access token from the time `clock` tells until its margin before
         * its end; or holding nothing, where it lasts no longer than the margin or did not say.
         * Whether it is held.
         *
         * @throws TypeError as `current()`
         */
        public function keep(Token $token, Clock|ClockInterface|null $clock = null): bool
        {
        }

        /**
         * It, holding `token` until `until`, a `DateTimeInterface`, the instant it is let go at:
         * for a token the caller read itself, whose margin and longest time it worked out. Neither
         * is taken off, so a token is held exactly as long as the caller says.
         *
         * @throws ValueError where the token is not UTF-8
         * @throws TypeError where `until` is no date the engines read
         */
        public function keepUntil(
            #[SensitiveParameter]
            Secret $token,
            DateTimeInterface $until,
        ): void {
        }

        /**
         * It, holding nothing: for a token the service refused before its end, which is asked for
         * again.
         */
        public function forget(): void
        {
        }
    }

    /**
     * A JWT one party makes about another for an audience (RFC 7523): a client's own proof
     * (`private_key_jwt` or `client_secret_jwt`), or a service account's grant. Its claims are
     * written in one order, `iss`, `sub`, `aud`, `iat`, `exp` and `jti`, then those added with
     * `claim()`, unless `order()` names another. It holds no key: `sign()` is handed one.
     */
    final class Assertion
    {
        /**
         * The assertion `issuer` makes about `subject`, for `audience`, issued at `at`, a
         * `DateTimeInterface`, in the whole second it is in, and lasting `lasts` seconds. For a
         * client's proof the issuer and the subject are both its id, and the audience is the token
         * endpoint (RFC 7523, section 3).
         *
         * @throws TypeError where `at` is no date the engines read
         * @throws ValueError where `lasts` is below zero
         */
        public function __construct(
            string $issuer,
            string $subject,
            string $audience,
            DateTimeInterface $at,
            int $lasts,
        ) {
        }

        /**
         * The same assertion, with `id` as its `jti`, which a service that refuses an assertion it
         * has seen remembers it by.
         */
        public function id(string $id): self
        {
        }

        /** The same assertion, naming the key it is signed by as `keyId`, its header's `kid`. */
        public function keyId(string $key_id): self
        {
        }

        /** The same assertion, with the claim `name` set to `value`, such as Google's `scope`. */
        public function claim(string $name, string $value): self
        {
        }

        /**
         * The same assertion, writing its claims in `names`' order: those it names first, each
         * where it is named, and the rest after them. `signingInput()` refuses an order that names
         * a claim twice.
         *
         * @param list<string> $names
         */
        public function order(array $names): self
        {
        }

        /**
         * Its header and its claims, each in base64url, joined by a dot: what is signed under
         * `algorithm`, for a caller whose key is held where nothing reads it, as a key vault holds
         * one.
         *
         * @throws OAuthError of `bad_setting` where a claim is named twice, its own and one added
         *     together, or the order names one twice, and of `unsigned` where JWS gives the
         *     algorithm no name
         */
        public function signingInput(Algorithm $algorithm): string
        {
        }

        /**
         * The assertion, signed with `key`, a `SharedKey`, a `PrivateKey` or a `Secret` that holds
         * one, under `algorithm`: a credential, so a `Secret`.
         *
         * @throws OAuthError as `signingInput()`
         * @throws OAuthError of `unsigned` where the key does not sign under the algorithm, with
         *     the crypto failure in its `$failure`
         * @throws CryptoError where the secret holds no key
         * @throws TypeError for a key of another type
         */
        public function sign(
            Algorithm $algorithm,
            #[SensitiveParameter]
            SharedKey|PrivateKey|Secret $key,
        ): Secret {
        }
    }

    /**
     * The proof key a client keeps for one authorization code (RFC 7636): it sends `challenge()`
     * with the browser, and the verifier itself with the code, so a code that was intercepted
     * cannot be exchanged by whoever intercepted it. It is a secret until the code is exchanged,
     * and leaves through `secret()` alone.
     */
    final class Verifier
    {
        /**
         * The bytes a verifier and a state are drawn from: 32, as RFC 7636 asks of a verifier in
         * section 4.1, which base64url writes as 43 characters.
         */
        public const int DRAWN_BYTES = 32;

        /** The most characters of a verifier (RFC 7636, section 4.1). */
        public const int MOST_VERIFIER_CHARS = 128;

        /**
         * `text`, as a verifier.
         *
         * @throws OAuthError of `bad_setting` where it is shorter than 43 or longer than
         *     `MOST_VERIFIER_CHARS` characters, or holds a character other than an ASCII letter, a
         *     digit, `-`, `.`, `_` or `~`
         * @throws ValueError where it is not UTF-8
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $text,
        ) {
        }

        /**
         * A verifier of `DRAWN_BYTES` drawn from `random`, a `Random\Randomizer`, or from
         * `random_bytes()` where it is left out.
         *
         * @throws OAuthError of `unrandom` where the source gave no bytes, with what it threw
         *     before it
         * @throws TypeError for a randomizer of another type
         */
        public static function drawn(?Randomizer $random = null): self
        {
        }

        /**
         * The verifier that writes `bytes`, `DRAWN_BYTES` of them, in base64url, as RFC 7636 asks
         * in section 4.1.
         *
         * @throws ValueError where there are not `DRAWN_BYTES` of them
         */
        public static function fromBytes(
            #[SensitiveParameter]
            string $bytes,
        ): self {
        }

        /**
         * The challenge sent with the browser: the SHA-256 of the verifier in base64url, for the
         * method `S256`.
         */
        public function challenge(): string
        {
        }

        /** The verifier, for the token request that exchanges the code. */
        public function secret(): Secret
        {
        }
    }

    /**
     * The value a client sends with a browser and expects it back with, so that an answer it did
     * not ask for is refused (RFC 6749, section 10.12). It is compared in time that does not depend
     * on where two differ, and leaves through `secret()` alone.
     */
    final class State
    {
        /**
         * The most characters of a state: one longer is no nonce but something carried through the
         * browser, which belongs in the client's own session.
         */
        public const int MOST_STATE_CHARS = 512;

        /**
         * `text`, as a state: one the client keeps for itself.
         *
         * @throws OAuthError of `bad_setting` where it is empty, longer than `MOST_STATE_CHARS`, or
         *     holds a character outside printable ASCII and the space (RFC 6749, appendix A.5)
         * @throws ValueError where it is not UTF-8
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $text,
        ) {
        }

        /**
         * A state of `Verifier::DRAWN_BYTES` drawn from `random`, a `Random\Randomizer`, or from
         * `random_bytes()` where it is left out, in base64url.
         *
         * @throws OAuthError as `Verifier::drawn()`
         */
        public static function drawn(?Randomizer $random = null): self
        {
        }

        /**
         * The state that writes `bytes`, `Verifier::DRAWN_BYTES` of them, in base64url.
         *
         * @throws ValueError where there are not `Verifier::DRAWN_BYTES` of them
         */
        public static function fromBytes(
            #[SensitiveParameter]
            string $bytes,
        ): self {
        }

        /** The state, for the URL it is sent in. */
        public function secret(): Secret
        {
        }
    }

    /**
     * What a browser is sent to the authorization endpoint with. Its parameters are written in one
     * order: `response_type`, `client_id`, `state`, `redirect_uri`, `scope`, `code_challenge` and
     * `code_challenge_method`, then those added with `with()`. It holds the state, so a dump shows
     * none of it.
     */
    final class Authorization
    {
        /**
         * The most bytes of the parameters a browser comes back with that are read, as they are
         * written.
         */
        public const int MOST_CALLBACK_BYTES = 65536;

        /** The most parameters a browser comes back with that are read. */
        public const int MOST_CALLBACK_FIELDS = 64;

        /**
         * A request for a code for the client `client_id`, sending `state` and the challenge of
         * `verifier`. Each is what keeps the code to the browser that asked for it, so neither is
         * left out.
         */
        public function __construct(string $client_id, State $state, Verifier $verifier)
        {
        }

        /**
         * The same request, naming `uri` as where the browser comes back to. It is sent again with
         * the code, as `Grant::authorizationCode()` sends it.
         */
        public function redirectUri(string $uri): self
        {
        }

        /** The same request, asking for `scope`: the scopes, joined by spaces. */
        public function scope(string $scope): self
        {
        }

        /**
         * The same request, with the parameter `name` set to `value`: `OpenID` Connect's `nonce`,
         * or one a service asks for.
         */
        public function with(string $name, string $value): self
        {
        }

        /**
         * The same request, written for an authorization endpoint that may be plain `http` to any
         * host, as `Grant::allowingHttp()` says.
         */
        public function allowingHttp(): self
        {
        }

        /**
         * The URL of the authorization endpoint `endpoint` with its parameters, after any query it
         * has (RFC 6749, section 3.1). It holds the state, and is handed to the browser alone.
         *
         * @throws OAuthError of `bad_url` where `endpoint` is not one a credential may be sent to,
         *     and of `bad_setting` where a value is empty, a parameter is named twice, or the
         *     redirect URI has a fragment, which RFC 6749 refuses in section 3.1.2
         */
        public function url(string $endpoint): Secret
        {
        }

        /**
         * The code a browser came back with to `url`, the redirect URI with its query, or the path
         * and query the request names, checked against the `state` it was sent with and, where the
         * service names itself in its answer, `issuer` (RFC 9207).
         *
         * @throws OAuthError of `malformed` where its parameters are longer than
         *     `MOST_CALLBACK_BYTES`, more than `MOST_CALLBACK_FIELDS`, name one twice or hold no
         *     code; of `wrong_state` where it holds no state or another; of `wrong_issuer` where
         *     `issuer` is given and the answer names no issuer or another; and of `refused` where
         *     it holds an `error`, named by it where it is a code
         */
        public static function callback(
            #[SensitiveParameter]
            string $url,
            State $state,
            ?string $issuer = null,
        ): Secret {
        }
    }

    /**
     * The request a device makes at the device authorization endpoint for its codes (RFC 8628,
     * section 3.1). Its body is the client's parameters and then the `scope`, and any other
     * parameter after them; it is written as a `Grant` is, and takes the same settings.
     */
    final class DeviceAuthorization
    {
        /** A request that asks for no scope: the service's default. */
        public function __construct()
        {
        }

        /** The same request, asking for `scope`: the scopes, joined by spaces. */
        public function scope(string $scope): self
        {
        }

        /**
         * The same request, with the parameter `name` set to `value`: one a service asks for that
         * RFC 8628 does not define, such as the `audience` or the `resource` a token is for.
         */
        public function with(string $name, string $value): self
        {
        }

        /**
         * The same request, written for an endpoint that may be plain `http` to any host, as
         * `Grant::allowingHttp()` says.
         */
        public function allowingHttp(): self
        {
        }

        /**
         * The same request, writing its body's parameters in `names`' order, as `Grant::order()`
         * says.
         *
         * @param list<string> $names
         */
        public function order(array $names): self
        {
        }

        /** The same request, written in `encoding`. */
        public function encoding(Encoding $encoding): self
        {
        }

        /**
         * The same request, reading no more than `bytes` of the answer, nor more than
         * `Grant::MOST_ANSWER_BYTES`, which `Device::read()` reads at most.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public function within(int $bytes): self
        {
        }

        /**
         * The same request, saying who sends it by its `User-Agent`, `agent`, as
         * `Grant::identified()` says.
         */
        public function identified(string $agent): self
        {
        }

        /**
         * The request that asks the device authorization endpoint `endpoint` for a device's codes
         * as `client`, which `Device::read()` reads the answer to: a sealed `POST` of a form that
         * asks for JSON, as `Grant::request()` writes one.
         *
         * @throws OAuthError as `Grant::request()`
         */
        public function request(string $endpoint, Client $client): Request
        {
        }

        /**
         * The request `request()` writes, with the client's secret or assertion left empty, as a
         * `Preview`.
         *
         * @throws OAuthError as `request()`, but for an empty credential
         */
        public function preview(string $endpoint, Client $client): Preview
        {
        }
    }

    /**
     * What a device authorization endpoint answered (RFC 8628, section 3.2): the code the device
     * presents, the code its user enters, and where. Each code is a `Secret`, and so is the
     * verification URI that carries the user code, each leaving through a method alone: the device
     * shows the user code and the verification URI to its user, and never the device code.
     */
    final class Device
    {
        /**
         * How many seconds a device waits between two requests for its token where the service did
         * not say (RFC 8628, section 3.2).
         */
        public const int INTERVAL = 5;

        /** Where the user enters the user code: short, for a person to type. */
        public readonly string $verificationUri;

        /** How many seconds both codes last from when they were answered. */
        public readonly int $expiresIn;

        /**
         * How many seconds the device waits at least between two requests for its token: as the
         * service said, or `INTERVAL`, and `Polling::SHORTEST` at least.
         */
        public readonly int $interval;

        /**
         * Refuses to make one: only `read()` does (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /**
         * The codes `response` gives. A success that holds an `error` and no `device_code` is a
         * refusal, and a `verification_url` is read where there is no `verification_uri`, as some
         * services name it so.
         *
         * @throws OAuthError of `busy`, `refused` and `too_large` as `Token::read()` throws them;
         *     of `tokenless` where it holds no `device_code`, or an empty one; of `malformed` where
         *     it is not one JSON object, each member once, with an empty or no `user_code`, no
         *     verification URI or no `expires_in`, or a member of another type than RFC 8628 gives
         *     it; and of `bad_url` where a verification URI is not `https`, or `http` to this
         *     machine
         * @throws Error where the response was not made by the extension
         */
        public static function read(Response $response): self
        {
        }

        /**
         * The same, taking verification URIs that are plain `http` to any host, for a service on a
         * network the caller trusts that serves no TLS.
         *
         * @throws OAuthError as `read()`, but for plain `http`
         */
        public static function readAllowingHttp(Response $response): self
        {
        }

        /** The code the device presents for its token, which its user never sees. */
        public function deviceCode(): Secret
        {
        }

        /** The code the user enters at the verification URI. */
        public function userCode(): Secret
        {
        }

        /**
         * Where the user goes with the user code already in it, such as by a QR code, where the
         * service gives one (section 3.3.1).
         */
        public function verificationUriComplete(): ?Secret
        {
        }

        /** The grant that presents its device code at the token endpoint. */
        public function grant(): Grant
        {
        }

        /** The polling for its token, starting at its interval. */
        public function polling(): Polling
        {
        }
    }

    /**
     * A device asking for its token until its user has answered (RFC 8628, section 3.5): how long
     * it waits before it asks again, and how that grows. Every refusal but a wait ends the polling,
     * the user's denial (`access_denied`) and the codes' end (`expired_token`) among them, named by
     * its code. It reads no clock: the caller waits, and stops at the codes' end.
     */
    final class Polling
    {
        /**
         * How many seconds longer every wait is once the service has said the device asks too often
         * (RFC 8628, section 3.5).
         */
        public const int SLOWER = 5;

        /** The fewest seconds between two requests, whatever the service says. */
        public const int SHORTEST = 1;

        /** How many seconds it waits between two requests now. */
        public readonly int $interval;

        /**
         * The polling that waits `interval` seconds between two requests, and `SHORTEST` at least.
         *
         * @throws ValueError where `interval` is below zero
         */
        public function __construct(int $interval)
        {
        }

        /**
         * The token `response`, the token endpoint's answer to the device's grant, gives; or
         * `null`, where the user has not yet answered, and the device waits its `$interval` before
         * it asks again.
         *
         * @throws OAuthError as `Token::read()`, but for a refusal named `authorization_pending` or
         *     `slow_down`, which are waits: `busy` is a wait the caller chooses, by
         *     `OAuthError::$retryAfter` where the service said
         */
        public function read(Response $response): ?Token
        {
        }

        /**
         * It, after a request that had no answer for the time the caller allowed, which the device
         * asks less often after (RFC 8628, section 3.5): every wait is twice as long. How many
         * seconds it waits now.
         */
        public function timedOut(): int
        {
        }
    }

    /**
     * The request that revokes a token at a revocation endpoint (RFC 7009, section 2.1): a refresh
     * token, an access token, or one of a type an extension defines, as when its user signs out, so
     * that none is left to be stolen. It is written as a `Grant` is, and takes the same settings.
     * The token is a `Secret`, which a dump never shows.
     */
    final class Revocation
    {
        /**
         * The revocation of `token`.
         *
         * @throws ValueError where the token is not UTF-8
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $token,
        ) {
        }

        /**
         * The same revocation, saying what type of token it revokes, `hint`: `access_token` or
         * `refresh_token`, or one an extension registers.
         */
        public function tokenTypeHint(string $hint): self
        {
        }

        /**
         * The same revocation, with the parameter `name` set to `value`: one a service asks for
         * that RFC 7009 does not define.
         */
        public function with(string $name, string $value): self
        {
        }

        /**
         * The same revocation, written for an endpoint that may be plain `http` to any host, as
         * `Grant::allowingHttp()` says.
         */
        public function allowingHttp(): self
        {
        }

        /**
         * The same revocation, writing its body's parameters in `names`' order, as `Grant::order()`
         * says.
         *
         * @param list<string> $names
         */
        public function order(array $names): self
        {
        }

        /** The same revocation, written in `encoding`. */
        public function encoding(Encoding $encoding): self
        {
        }

        /**
         * The same revocation, reading no more than `bytes` of the answer, nor more than
         * `Grant::MOST_ANSWER_BYTES`: a refusal's body is read for its code, and a success's not at
         * all.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public function within(int $bytes): self
        {
        }

        /**
         * The same revocation, saying who sends it by its `User-Agent`, `agent`, as
         * `Grant::identified()` says.
         */
        public function identified(string $agent): self
        {
        }

        /**
         * The request that revokes it at the revocation endpoint `endpoint` as `client`, whose
         * answer `read()` reads: a sealed `POST` of a form that asks for JSON, as
         * `Grant::request()` writes one.
         *
         * @throws OAuthError as `Grant::request()`
         * @throws OAuthError of `bad_setting` where the token is empty
         */
        public function request(string $endpoint, Client $client): Request
        {
        }

        /**
         * The request `request()` writes, with the token and the client's secret or assertion left
         * empty, as a `Preview`.
         *
         * @throws OAuthError as `request()`, but for an empty credential
         */
        public function preview(string $endpoint, Client $client): Preview
        {
        }

        /**
         * That `response` says the token is revoked: any success does, as the service answers `200`
         * both for a token it revoked and for one it did not know (RFC 7009, section 2.2), and what
         * the body says is not read.
         *
         * @throws OAuthError of `busy` for `429` and `503`, after which the token is still to be
         *     taken as valid and its revocation asked again; and of `refused` for any other status
         *     that is no success, named by its code, such as `unsupported_token_type`
         * @throws Error where the response was not made by the extension
         */
        public static function read(Response $response): void
        {
        }
    }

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
         *     of `malformed` where it is not one JSON object, each member once, whose endpoints are
         *     strings and whose lists are lists of strings; of `wrong_issuer` where it names no
         *     issuer or another; and of `bad_url` where an endpoint read is not one a credential
         *     may be sent to, either naming the endpoint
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
         *     that id is of another kind; of `unknown_key` where the set holds no such key; and
         *     where the set could not be fetched and none kept has the key: of `unanswered` where
         *     nothing answered, with what `send` threw before it; of `busy` and `refused` for a
         *     status that is no success; of `too_large` for an answer past the limits; and of
         *     `malformed` for one that is no key set
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *     of another type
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
         *     critical or names no algorithm JWS registers a signature under, and as `key()` throws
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
         *     token, is of another issuer, or names a claim by nothing; and where the issuer is a
         *     template, as `https://id.example/{tenant}` is, which is the issuer of no token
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
         *     asked: `malformed`, `wrong_algorithm`, `wrong_issuer`, `wrong_type`, `bound`,
         *     `wrong_audience`, `expired`, `not_yet_valid`, `unknown_key`, `unfit_key` and
         *     `wrong_signature`; and `unchecked` where its issuer's keys could not be had, with the
         *     `OAuthError` why as its `$unchecked`, and what `send` threw before that
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *     of another type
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
         *     answers `403`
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
         *     as none of the issuer's does; of `inactive`; of `bound` and `wrong_type` where the
         *     answer's `token_type` is `DPoP` or other than `Bearer`; of `wrong_issuer`,
         *     `wrong_audience`, `expired` and `not_yet_valid`; and of `unchecked` where the issuer
         *     did not answer, refused the API's own credentials, answered another status than
         *     success or what RFC 7662 does not write, with the `OAuthError` why as its
         *     `$unchecked` and what `send` threw before that
         * @throws TypeError where `send` is no callable or answered no `Response`, or the clock is
         *     of another type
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
         *     has a login or a fragment, which an identifier never has (RFC 9728, section 1.2)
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
         *     credential may be sent to, naming the member; and of `bad_setting` where a scope is
         *     none RFC 6749 (section 3.3) writes, or a method is not one of the three RFC 6750
         *     defines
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
         *     of `malformed` where it is not one JSON object, each member once, of the types RFC
         *     9728 gives them; of `wrong_resource` where it names no API or another; and of
         *     `bad_url` where an authorization server is not an issuer a credential may be sent to,
         *     naming the member
         * @throws Error where the response was not made by the extension, which PHP never makes of
         *     a final class of it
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
         *     final class of it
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
         *     printable ASCII, or a scope is empty or holds one that RFC 6749 (section 3.3) leaves
         *     out of a scope: a space, a quote or a backslash
         */
        public function header(): string
        {
        }
    }
}
