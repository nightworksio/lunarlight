<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use LogicException;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Stringable;

/**
 * A secret both sides hold: what an HMAC is keyed with. It is a {@see Secret}, so nothing that
 * prints, dumps or encodes it shows the key.
 */
final readonly class SharedKey implements JsonSerializable, Stringable
{
    private function __construct(private Secret $secret) {}

    /**
     * The key whose bytes are `secret`'s, as a webhook's signing secret is written, named after
     * the secret.
     *
     * @throws KeyError as `invalid` where the secret is empty: an HMAC under no key is one anybody
     *                  can make
     */
    public static function of(Secret $secret): self
    {
        return $secret->expose() === '' ? throw new KeyError(Reason::Invalid, $secret->name) : new self($secret);
    }

    /** The name of the secret the key was read from, where it has one. */
    public function name(): ?string
    {
        return $this->secret->name;
    }

    /** The key's bytes, still a secret. */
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
        throw new LogicException('a shared key is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a shared key is not unserialised: make it with SharedKey::of');
    }
}
