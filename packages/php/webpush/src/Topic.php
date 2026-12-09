<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use SensitiveParameter;

/**
 * A name a message is sent under (RFC 8030, section 5.4): a push service holds one message of a
 * topic for a browser that is away, and a newer one replaces it.
 */
final readonly class Topic
{
    /** The most characters a topic has, as RFC 8030 has it. */
    public const int MOST_CHARS = 32;

    private function __construct(#[SensitiveParameter] public string $text) {}

    /**
     * The topic `text`: 1 to {@see Topic::MOST_CHARS} characters of base64url's alphabet, which is
     * what RFC 8030 has a push service take; one answers 400 to any other.
     *
     * @throws WebPushError as `topic` where it is not one
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        if (preg_match('/\A[A-Za-z0-9_-]{1,' . self::MOST_CHARS . '}\z/', $text) !== 1) {
            throw new WebPushError(Kind::Topic);
        }

        return new self($text);
    }
}
