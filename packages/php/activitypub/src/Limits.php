<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;

/**
 * How much of a document is read: its bytes, and how deep its arrays and objects nest.
 *
 * By default 256 KiB, 32 deep: far past any actor's document, and small enough that a request
 * naming a hostile document costs its reader little. A document is read whole before any of it is
 * used, so the bytes bound the time and the memory a reading takes.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /** @throws InvalidArgumentException where either is negative */
    public function __construct(private int $bytes = 256 * 1024, private int $depth = 32)
    {
        Bounds::counts($bytes, $depth);
    }

    /**
     * The same limits, reading at most `bytes` bytes of a document.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->depth);
    }

    /**
     * The same limits, reading arrays and objects nested at most `depth` deep.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function depth(int $depth): self
    {
        return new self($this->bytes, $depth);
    }

    /** The most bytes of a document read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The deepest arrays and objects nest in a document read. */
    public function mostDepth(): int
    {
        return $this->depth;
    }
}
