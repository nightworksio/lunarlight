<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use LogicException;
use Lunarlight\Crypto\Internal\Held;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Stringable;

/**
 * The private half of a key pair an agreement is made with: a scalar on P-256, its 32 bytes
 * big-endian. It is a {@see Secret}, so nothing that prints, dumps or encodes it shows the key.
 * Whether the scalar is one of the curve's is the implementation's to say, as Rust's says it.
 */
final readonly class AgreementPrivateKey implements JsonSerializable, Stringable
{
    /** The bytes of a scalar on P-256. */
    public const int LENGTH = 32;

    private function __construct(private Secret $secret) {}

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

    /** The name of the secret it was read from, where it has one. */
    public function name(): ?string
    {
        return $this->secret->name;
    }

    /** Its bytes, still a secret. */
    public function secret(): Secret
    {
        return $this->secret;
    }

    /** The redaction, as the secret's own writes it. */
    public function __toString(): string
    {
        return $this->secret->redacted();
    }

    /** The redaction, as the secret's own writes it. */
    public function jsonSerialize(): string
    {
        return $this->secret->redacted();
    }

    /** @return array{secret: string} the secret's name, never its bytes */
    public function __debugInfo(): array
    {
        return ['secret' => $this->secret->redacted()];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('an agreement key is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('an agreement key is not unserialised: make it from its secret');
    }
}
