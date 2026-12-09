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
 * The secret a browser makes for one push subscription and hands out as `auth` (RFC 8291, section
 * 3.2), which a sender mixes into every message's key, so that only a sender it was handed to can
 * make a message the browser accepts. It is a {@see Secret}, so nothing shows it.
 */
final readonly class AuthSecret implements JsonSerializable, Stringable
{
    /** The bytes of an authentication secret. */
    public const int LENGTH = 16;

    private function __construct(private Secret $secret) {}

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
        throw new LogicException('an auth secret is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('an auth secret is not unserialised: make it from its secret');
    }
}
