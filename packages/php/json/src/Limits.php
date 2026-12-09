<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use InvalidArgumentException;

/**
 * The most a text may be read at: how many bytes, and how many arrays and objects may be open at
 * once. A megabyte and 128, as in Rust: more than a document kept by hand or a service's answer
 * needs, and little enough that a hostile one costs nothing.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    public const int BYTES = 1024 * 1024;

    public const int DEPTH = 128;

    /** @throws InvalidArgumentException where either is negative */
    public function __construct(private int $bytes = self::BYTES, private int $depth = self::DEPTH)
    {
        if ($bytes < 0 || $depth < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }

    /**
     * The same limits, reading at most `bytes` bytes.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->depth);
    }

    /**
     * The same limits, reading at most `depth` arrays and objects open at once.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function depth(int $depth): self
    {
        return new self($this->bytes, $depth);
    }

    /** The most bytes read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most arrays and objects open at once. */
    public function mostDepth(): int
    {
        return $this->depth;
    }
}
