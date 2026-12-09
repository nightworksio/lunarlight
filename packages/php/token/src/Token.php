<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use JsonSerializable;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use Lunarlight\Token\Internal\Drawn;
use Random\Randomizer;
use Stringable;

/**
 * A token, which opens what it was made for to whoever holds it.
 *
 * It is a {@see Secret}: printing, dumping and encoding it write the redaction and never the token,
 * and it cannot be serialised. It leaves only through {@see Token::expose()}, where the caller
 * writes it into the link or the cookie it is sent in. Whoever keeps it keeps its {@see Hash}
 * instead.
 */
final readonly class Token implements JsonSerializable, Stringable
{
    use HoldsSecret;

    /** The random bytes of a token made by {@see Token::random()}: 256 bits, in 43 characters of base64url. */
    public const int RANDOM_BYTES = 32;

    /** @internal */
    public function __construct(Secret $token)
    {
        $this->secret = $token;
    }

    /**
     * A token of {@see Token::RANDOM_BYTES} drawn from `random`, the host's own where none is given,
     * and nothing else, in base64url: one that carries no claim, for a caller that keeps its
     * {@see Hash} and finds what it opens by that, such as an API token.
     *
     * @throws TokenError as `unrandom` where `random` had no bytes to give: a guessable token is
     *                    never made in their place
     */
    public static function random(?Randomizer $random = null): self
    {
        return new self(Secret::of(Base64Url::encoded(Drawn::bytes($random, self::RANDOM_BYTES))));
    }

    /** The token, to write into the link or the cookie it is sent in. */
    public function expose(): string
    {
        return $this->secret->expose();
    }

    /** The hash its owner keeps in its place. */
    public function hash(): Hash
    {
        return Hash::of($this->secret->expose());
    }
}
