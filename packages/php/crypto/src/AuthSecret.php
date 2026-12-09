<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use Lunarlight\Crypto\Internal\Held;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use Stringable;

/**
 * The secret a browser makes for one push subscription and hands out as `auth` (RFC 8291, section
 * 3.2), which a sender mixes into every message's key, so that only a sender it was handed to can
 * make a message the browser accepts. It is a {@see Secret}, so nothing shows it.
 */
final readonly class AuthSecret implements JsonSerializable, Stringable
{
    use HoldsSecret;

    /** The bytes of an authentication secret. */
    public const int LENGTH = 16;

    private function __construct(Secret $secret)
    {
        $this->secret = $secret;
    }

    /**
     * The secret whose bytes are `secret`'s, named after it.
     *
     * @throws KeyError as `invalid` where they are not {@see self::LENGTH}
     */
    public static function of(Secret $secret): self
    {
        return new self(Held::read($secret, self::LENGTH, false));
    }

    /**
     * The secret `secret` writes in base64url without padding, as a browser hands out `auth`.
     *
     * @throws KeyError as `encoding` where it is not, or as `invalid`
     */
    public static function fromBase64url(Secret $secret): self
    {
        return new self(Held::read($secret, self::LENGTH, true));
    }

    /** Its bytes, still a secret. */
    public function secret(): Secret
    {
        return $this->secret;
    }
}
