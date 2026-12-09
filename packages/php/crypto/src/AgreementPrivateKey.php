<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use Lunarlight\Crypto\Internal\Held;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use Stringable;

/**
 * The private half of a key pair an agreement is made with: a scalar on P-256, its 32 bytes
 * big-endian. It is a {@see Secret}, so nothing that prints, dumps or encodes it shows the key.
 * Whether the scalar is one of the curve's is the implementation's to say, as Rust's says it.
 */
final readonly class AgreementPrivateKey implements JsonSerializable, Stringable
{
    use HoldsSecret;

    /** The bytes of a scalar on P-256. */
    public const int LENGTH = 32;

    private function __construct(Secret $secret)
    {
        $this->secret = $secret;
    }

    /**
     * The key whose scalar is `secret`'s bytes, named after the secret.
     *
     * @throws KeyError as `invalid` where they are not {@see self::LENGTH}
     */
    public static function of(Secret $secret): self
    {
        return new self(Held::read($secret, self::LENGTH, false));
    }

    /**
     * The key whose scalar `secret` writes in base64url without padding.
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
