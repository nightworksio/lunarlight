<?php

// The classes ext-lunarlight registers for `oauth`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\OAuth\`: a token held until it ends, the assertion a client signs,
// PKCE, a browser's authorization and its callback, a device's, and a revocation. The stubs of
// `oauth` are a file for each part of it, `oauth.stub.php` and `oauth-<part>.stub.php`. A plain
// value is a `readonly` property, which the extension serves by a getter, and a token, a code, a
// secret or an assertion leaves through a method alone, as a `Secret`. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\OAuth {
    use DateTimeInterface;
    use Error;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\Algorithm;
    use Lunarlight\Crypto\CryptoError;
    use Lunarlight\Crypto\PrivateKey;
    use Lunarlight\Crypto\SharedKey;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use Random\Randomizer;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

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
         *                    together, or the order names one twice, and of `unsigned` where JWS gives the
         *                    algorithm no name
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
         *                    the crypto failure in its `$failure`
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
         *                    `MOST_VERIFIER_CHARS` characters, or holds a character other than an ASCII letter, a
         *                    digit, `-`, `.`, `_` or `~`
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
         *                    before it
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
         *                    holds a character outside printable ASCII and the space (RFC 6749, appendix A.5)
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
         *                    and of `bad_setting` where a value is empty, a parameter is named twice, or the
         *                    redirect URI has a fragment, which RFC 6749 refuses in section 3.1.2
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
         *                    `MOST_CALLBACK_BYTES`, more than `MOST_CALLBACK_FIELDS`, name one twice or hold no
         *                    code; of `wrong_state` where it holds no state or another; of `wrong_issuer` where
         *                    `issuer` is given and the answer names no issuer or another; and of `refused` where
         *                    it holds an `error`, named by it where it is a code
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
         *                    of `tokenless` where it holds no `device_code`, or an empty one; of `malformed` where
         *                    it is not one JSON object, each member once, with an empty or no `user_code`, no
         *                    verification URI or no `expires_in`, or a member of another type than RFC 8628 gives
         *                    it; and of `bad_url` where a verification URI is not `https`, or `http` to this
         *                    machine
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
         *                    `slow_down`, which are waits: `busy` is a wait the caller chooses, by
         *                    `OAuthError::$retryAfter` where the service said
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
         *                    taken as valid and its revocation asked again; and of `refused` for any other status
         *                    that is no success, named by its code, such as `unsupported_token_type`
         * @throws Error where the response was not made by the extension
         */
        public static function read(Response $response): void
        {
        }
    }
}
