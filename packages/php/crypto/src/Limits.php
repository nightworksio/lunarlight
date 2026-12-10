<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use InvalidArgumentException;

/**
 * How much of a JWK set is read: how many bytes of JSON, and how many keys, those passed over
 * among them. 256 KiB and 64 keys, as in Rust: room for every key a provider publishes at once,
 * several times over.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    public const int BYTES = 256 * 1024;

    public const int KEYS = 64;

    /** @throws InvalidArgumentException where either is negative */
    public function __construct(private int $bytes = self::BYTES, private int $keys = self::KEYS)
    {
        if ($bytes < 0 || $keys < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }

    /**
     * The same limits, reading at most `bytes` bytes of JSON.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->keys);
    }

    /**
     * The same limits, reading a set of at most `keys` keys, those passed over among them.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function keys(int $keys): self
    {
        return new self($this->bytes, $keys);
    }

    /** The most bytes of JSON. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most keys in the set, those passed over among them. */
    public function mostKeys(): int
    {
        return $this->keys;
    }
}
