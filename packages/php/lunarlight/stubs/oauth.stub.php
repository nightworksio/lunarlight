<?php

// The classes ext-lunarlight registers for `oauth`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\OAuth\`: why a request is refused and an API refuses a token, a
// client and the grants it asks a token by, what a request shows, and the token an answer gives.
// The stubs of `oauth` are a file for each part of it, this one and `oauth-<part>.stub.php`; the
// services that write OAuth their own way are in `oauth-vendors.stub.php`. A plain value is a
// `readonly` property, which the extension serves by a getter, and a token, a code, a secret or an
// assertion leaves through a method alone, as a `Secret`. It is never loaded: the extension defines
// these classes. The extension's `tests/StubTest.php` holds each class, property and method here to
// the extension's own.

declare(strict_types=1);

namespace Lunarlight\OAuth {
    use Error;
    use Lunarlight\Crypto\Failure;
    use Lunarlight\Http\BaseFault;
    use Lunarlight\Http\Method;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use RuntimeException;
    use SensitiveParameter;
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

        /**
         * The service's rate limit was reached, and it takes no more requests for a while: `429`.
         */
        case RateLimited = 'rate_limited';

        /** The service cannot answer now, and asked to be asked again later: `503`. */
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
    final class OAuthError extends RuntimeException implements Explain, Refusal
    {
        /** What was wrong. */
        public readonly Reason $reason;

        /** The status the service answered with, where it answered. */
        public readonly ?int $status;

        /**
         * The error code a refusal named, such as `invalid_grant`, where it named one OAuth's way:
         * a short word of lower-case letters and `_`. It is `Exception`'s own property, which PHP
         * lets no class declare again with a type or as `readonly`, so its type and that it is only
         * read are said here.
         *
         * @var ?string
         *
         * @readonly
         */
        public $code;

        /**
         * The first number of the `error_codes` some services add to a refusal, where there is one.
         */
        public readonly ?int $number;

        /**
         * How many milliseconds a service that is busy, or whose rate limit was reached, asked to
         * be left alone, by its `Retry-After`, where it said.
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

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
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
    final class Refused extends RuntimeException implements Explain, Refusal
    {
        /** Why it is not taken. */
        public readonly RefusedKind $reason;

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

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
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
            string $subjectType,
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
            string $actorType,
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
            ?string $redirectUri = null,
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
        public static function extension(string $grantType): self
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
        public function requestedTokenType(string $tokenType): self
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
         *                    plain `http` elsewhere than this machine among them unless `allowingHttp()` allows
         *                    it, and of `bad_setting` where a value is empty, a parameter is named twice, its own
         *                    and the client's together, the order names one twice, or the agent cannot be sent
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
         *                    is no success, or a success that names an error; of `too_large` where the body is
         *                    longer than `Grant::MOST_ANSWER_BYTES` or was dropped for being so; of `malformed`
         *                    where it is not one JSON object, each member once, of the types RFC 6749 gives them;
         *                    and of `tokenless` where it holds no `access_token`, or one that cannot be sent in a
         *                    header
         * @throws Error where the response was not made by the extension, which PHP never makes of
         *               a final class of it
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
}
