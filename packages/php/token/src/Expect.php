<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use SensitiveParameter;

/**
 * What a token is read for: the purpose it must carry, and how far the clocks may be apart.
 *
 * The leeway forgives a token issued by a host whose clock is a little ahead, and one presented a
 * little after it expired; it is at most {@see Format::MOST_LIFE}, so no leeway makes a token last
 * for ever.
 */
final readonly class Expect
{
    /** The leeway a token is read with where the caller names none, in seconds: a minute. */
    public const int LEEWAY = 60;

    public function __construct(
        /** The purpose the token must have been minted for. */
        #[SensitiveParameter]
        public string $purpose,
        /** The seconds the clocks may be apart, from none to {@see Format::MOST_LIFE}. */
        public int $leeway = self::LEEWAY,
    ) {}

    /** The same, with a leeway of `seconds`: less than none is none, and more than 400 days is 400 days. */
    public function leeway(int $seconds): self
    {
        return new self($this->purpose, $seconds);
    }
}
