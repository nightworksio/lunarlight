<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use RuntimeException;
use SensitiveParameter;

/**
 * Why a token is refused, or could not be made.
 *
 * It never holds the token, nor says which part of a forged one was wrong beyond its kind: a
 * forger learns nothing from a refusal that it did not send.
 */
final class TokenError extends RuntimeException implements Explain
{
    /** What it means that a presented token is refused. */
    private const string REFUSED = 'Whoever presented it is not let in, and nothing it opens was done.';

    /** What to do about a refused token: it is no fault of the application. */
    private const string ASK_AGAIN = 'Ask for a new link or token, and use it before it expires.';

    /** What it means that the caller's own input was refused. */
    private const string UNMADE = 'No token was made or read.';

    /** @internal */
    public function __construct(
        /** What went wrong. */
        public readonly Kind $reason,
        /** What the host's means said, where one failed. */
        #[SensitiveParameter]
        public readonly ?string $cause = null,
    ) {
        parent::__construct($cause === null ? $reason->says() : "{$reason->says()}: {$cause}");
    }

    /** What went wrong, in `snake_case`: the name of the {@see TokenError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What went wrong. */
    public function reason(): Kind
    {
        return $this->reason;
    }

    public function explain(Code $code): Problem
    {
        [$what, $means, $todo] = match ($this->reason) {
            Kind::Malformed, Kind::UnknownVersion, Kind::UnknownKey, Kind::BadSignature => [
                'The token is not one this application made.',
                self::REFUSED,
                'Use the link or the token as it was sent, whole; a link made under a key since retired opens nothing.',
            ],
            Kind::WrongPurpose => [
                'The token was made for something else.',
                self::REFUSED,
                'Use the link that was sent for this.',
            ],
            Kind::NotYetValid => [
                'The token is not valid yet.',
                self::REFUSED,
                'Check that the clocks of the host that made it and of this one are set.',
            ],
            Kind::Expired => ['The token has expired.', self::REFUSED, self::ASK_AGAIN],
            Kind::AlreadyUsed => ['The token was used before, and is used once.', self::REFUSED, self::ASK_AGAIN],
            Kind::BadKeyId, Kind::WeakKey, Kind::WrongKey => [
                'A key is not one tokens are signed or read with.',
                self::UNMADE,
                'Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes '
                    . 'or more, or an Ed25519 key.',
            ],
            Kind::BadPurpose, Kind::BadLasts, Kind::BadSubject => [
                'What a token was asked to carry is outside what a token carries.',
                self::UNMADE,
                'Name the purpose by 1 to 64 letters, digits, `-` and `_`, let it last from a second to 400 days, and '
                    . 'keep a subject from 1 to 128 bytes.',
            ],
            Kind::BadTime => [
                'The clock reads a time no token is written at.',
                self::UNMADE,
                "Check the host's clock.",
            ],
            Kind::BadHash => [
                'A kept hash of a token is not written as one.',
                self::UNMADE,
                "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256.",
            ],
            Kind::Crypto => [
                'The key could not sign or check a token here.',
                self::UNMADE,
                'Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take.',
            ],
            Kind::Unrandom => [
                'No random bytes could be drawn.',
                self::UNMADE,
                'Check that the host has a source of random bytes; no token is made from a weaker one.',
            ],
        };

        return new Problem($code, $what, $means, $todo)->withDetail($this->getMessage());
    }
}
