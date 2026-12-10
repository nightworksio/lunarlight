<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use LogicException;
use Lunarlight\Http\Response;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\JsonObject;
use Lunarlight\OAuth\Internal\Answer;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * A token a token endpoint gave (RFC 6749, section 5.1; RFC 8693, section 2.2.1).
 *
 * Every token in it is a {@see Secret}, named by the member it was read from, so a token shown
 * anywhere is shown as `[REDACTED:access_token]`.
 */
final readonly class Token
{
    /**
     * The most bytes of a token endpoint's or a provider's answer that are read. A token answer is
     * a few kilobytes, an ID token and a refresh token in it included, and a provider's metadata
     * less; this leaves room for a large one and bounds what a hostile one makes this read.
     */
    public const int MOST_ANSWER_BYTES = 65_536;

    private function __construct(
        /** The access token. */
        public Secret $accessToken,
        /**
         * How the access token is sent, as the service names it: `Bearer` most often, in any case
         * (RFC 6749, section 5.1).
         */
        #[SensitiveParameter]
        public ?string $tokenType,
        /**
         * How long the access token lasts from when it was answered, in whole seconds, where the
         * service said. A negative lifetime is none, and one past the largest PHP integer is that.
         */
        public ?int $expiresIn,
        /** The refresh token, where one was given and is not empty. */
        public ?Secret $refreshToken,
        /**
         * The ID token of OpenID Connect, where one was given and is not empty. It is handed over
         * as it came: checking its signature and its claims is the reader of JWTs' work.
         */
        public ?Secret $idToken,
        /**
         * The scopes the token was given, joined by spaces, where the service said: it says so
         * where they differ from those asked for.
         */
        #[SensitiveParameter]
        public ?string $scope,
        /** The type of the token a token exchange issued (RFC 8693, section 2.2.1). */
        #[SensitiveParameter]
        public ?string $issuedTokenType,
    ) {}

    /**
     * The token `response` gives.
     *
     * A success that holds an `error` and no `access_token` is a refusal, as some services answer
     * one with `200`. A member whose value is `null` is read as absent.
     *
     * @throws Failure {@see Reason::Busy} for `429` and `503`; {@see Reason::Refused} for any other
     *                 status that is no success, or a success that names an error;
     *                 {@see Reason::TooLarge} where the body is longer than
     *                 {@see Token::MOST_ANSWER_BYTES} or was dropped for being so;
     *                 {@see Reason::Malformed} where it is not one JSON object, each member once, of
     *                 the types RFC 6749 gives them; and {@see Reason::Tokenless} where it holds no
     *                 `access_token`, or one that cannot be sent in a header: empty, or with a byte
     *                 that is not printable ASCII
     */
    public static function read(#[SensitiveParameter] Response $response): self
    {
        $root = Answer::object(Answer::body($response));
        $access = Answer::text($root, 'access_token');
        if ($access === null) {
            $code = Answer::text($root, 'error');
            if ($code === null) {
                throw new Failure(Reason::Tokenless);
            }
            throw new Failure(Reason::Refused, $response->status, Answer::isCode($code) ? $code : null);
        }
        if (preg_match('/^[\x21-\x7e]+$/D', $access) !== 1) {
            throw new Failure(Reason::Tokenless);
        }

        return new self(
            Secret::named('access_token', $access),
            Answer::text($root, 'token_type'),
            self::lasts($root),
            self::secret($root, 'refresh_token'),
            self::secret($root, 'id_token'),
            Answer::text($root, 'scope'),
            Answer::text($root, 'issued_token_type'),
        );
    }

    /** @throws Failure */
    private static function secret(JsonObject $root, string $name): ?Secret
    {
        $value = Answer::text($root, $name);

        return $value === null || $value === '' ? null : Secret::named($name, $value);
    }

    /**
     * The `expires_in` of `root`: its whole seconds, none for a negative count. A number written
     * as a string of digits is read too, as some services write it so.
     *
     * @throws Failure {@see Reason::Malformed} where it is there and is no whole number
     */
    private static function lasts(JsonObject $root): ?int
    {
        $lasts = $root->member('expires_in');
        if ($lasts === null) {
            return null;
        }
        $written = match (true) {
            $lasts instanceof JsonNumber => $lasts->written(),
            \is_string($lasts) && !str_starts_with($lasts, '-') => $lasts,
            default => throw new Failure(Reason::Malformed),
        };
        $digits = str_starts_with($written, '-') ? substr($written, 1) : $written;
        if (preg_match('/^[0-9]+$/D', $digits) !== 1) {
            throw new Failure(Reason::Malformed);
        }

        return $digits === $written ? Answer::count($digits) ?? \PHP_INT_MAX : 0;
    }

    /**
     * What came with it, each token in it redacted.
     *
     * @return array<string, int|string|null>
     */
    public function __debugInfo(): array
    {
        return [
            'accessToken' => $this->accessToken->redacted(),
            'tokenType' => $this->tokenType,
            'expiresIn' => $this->expiresIn,
            'refreshToken' => $this->refreshToken?->redacted(),
            'idToken' => $this->idToken?->redacted(),
            'scope' => $this->scope,
            'issuedTokenType' => $this->issuedTokenType,
        ];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a token is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a token is not unserialised: make it with Token::read');
    }
}
